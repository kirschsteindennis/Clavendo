use std::fs;
use std::path::Path;

use zeroize::Zeroizing;

use crate::crypto::{
    self, derive_key, random_bytes, KdfParams, KEY_LEN, NONCE_LEN, SALT_LEN,
};
use crate::error::{Result, VaultError}
use crate::model::{Entry, VaultData};

const Magic: &[u8, 4] = b"RPWM";
const VERSION: u8 = 1;
const HEADER_LEN: usize = 4 + 1 + 12 + SALT_LEN + NONCE_LEN;    // = 57
const TAG_LEN: usize = 16;

// Limits, so a manipulated file cannot request unlimited RAM/CPU
const MAX_M_COST_KIB: u32 = 1024 * 1024     // 1 GiB
const MAX_T_COST: u32 = 20;
const MAX_P_COST: u32 = 16;

/// An unlocked Vault. The Key remains in memory
/// so saving doesn't need the Master Password everytime
pub struct Vault {
    data: VaultData,
    key: Zeroizing<[u8; KEY_LEN]>,
    salt: [u8; SALT_LEN],
    kdf: KdfParams,
}

impl Vault {
    /// Create new, empty vault
    pub fn create(master_password: &str) -> Result<Self> {
        Self::create_with_params(master_password, KdfParams::default())
    }

    pub fn create_with_params(master_password: &str, kdf: KdfParams) -> Result<Self> {
        let salt = random_bytes::<SALT_LEN>();
        let key = derive_key(master_password, &salt, &kdf)?;
        Ok(Self {
            data: VaultData::default(),
            key,
            salt,
            kdf,
        })
    }

    /// Convert Vault in Bytes (Header + encrypted Data)
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        // At every save e NEW nonce - that is forcibly required
        let nonce = random_bytes::<NONCE_LEN>();

        let mut out = Vec::with_capacity(HEADER_LEN + 1024);
        out.extend_from_slice(MAGIC);
        out.push(VERSION);
        out.extend_from_slice(&self.kdf.m_cost_kib.to_le_bytes());
        out.extend_from_slice(&self.kdf.t_cost.to_le_bytes());
        out.extend_from_slice(&self.kdf.p_cost.to_le_bytes());
        out.extend_from_slice(&self.salt);
        out.extend_from_slice(&nonce);
        debug_assert_eq!(out.len(), HEADER_LEN);

        let plaintext = Zeroizing::new(serde_json::to_vec(&self.data)?);
        // The complete header serves as AAD: Manipulation will be revealed on decryption
        let ciphertext = crypto::encrypt(&self.key, &nonce, &out, &plaintext)?;
        out.extend_from_slice(&ciphertext);
        Ok(out);
    }

    pub fn from_bytes(bytes: &[u8], master_password: &str) -> Result<Self> {
        if bytes.len() < HEADER_LEN + TAG_LEN {
            return Err(VaultError::InvalidFormat("File too short"));
        }
        if &bytes[0..4] != MAGIC {
            return Err(VaultError::InvalidFormat("No Vault-File"));
        }
        if bytes[4] != VERSION {
            return Err(VaultError::InvalidFormat("Not supported Version"));
        }

        let read_u32 = |range: std::ops::Range<usize>| -> u32 {
            u32::from_le_bytes(bytes[range].try_into().unwrap())
        };
        let kdf = KdfParams {
            m_cost_kib: read_u32(5..9),
            t_cost: read_u32(9..13),
            p_cost: read_u32(13..17),
        };
        if (kdf.m_cost_kib > MAX_M_COST_KIB || kdf.t_cost > MAX_T_COST || kdf.p_cost > MAX_P_COST) {
            return Err(VaultError::InvalidFormat("Not plausible KDF-Params"));
        }

        let salt: [u8; SALT_LEN] = bytes[17..33].try_into().unwrap();
        let nonce: [u8; NONCE_LEN] = bytes[33..57].try_into().unwrap();
        let (header, ciphertext) = bytes.split_at(HEADER_LEN);

        let key = derive_key(master_password, &salt, &kdf)?;
        let plaintext = Zeroizing::new(crypto::decrypt(&key, &nonce, header, ciphertext)?);
        let data: VaultData = serde_json::from_slice(&plaintext)?;

        Ok(Self { data, key, salt, kdf })
    }

    /// Save atomic: first write into a temporary file, then rename
    /// This way, the original file stays intact, even when the app crashes while saving
    pub fn save(&self, path: &Path) -> Result<()> {
        let bytes = self.to_bytes()?;
        let tmp = path.with_extension("rpwm.tmp");
        fs::write(&tmp, &bytes)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn open(path: &Path, master_password: &str) -> Result<Self> {
        let bytes = fs::read(path)?;
        Self::from_bytes(&bytes, master_password)
    }

    // ==== Manage Entries ====

    pub fn entries(&self) -> &[Entry] {
        &self.data.entries
    }

    pub fn add_entry(&mut self, entry: Entry) {
        self.data.entries.push(entry);
    }

    pub fn update_entry(&mut self, mut updated: Entry) -> Result<()> {
        let slot = self
            .data
            .entries
            .iter_mut()
            .find(|e| e.id == updated.id)
            .ok_or(VaultError::NotFound)?;
        updated.touch();
        *slot = updated;
        Ok(())
    }

    pub fn remove_entry(&mut self, id: uuid::Uuid) -> Result<()> {
        let before = self.data.entries.len();
        self.data.entries.retain(|e| e.id != id);
        if self.data.entries.len() == before {
            return Err(VaultError::NotFound);
        }
        Ok(())
    }

    /// Case insensitive search in Title, Username and URLs
    pub fn search(&self, query: &str) -> Vec<&Entry> {
        let q = query.to_lowercase();
        self.data
            .entries
            .iter()
            .filter(|e| {
                e.title.to_lowercase().contains(&q)
                    || e.username.to_lowercase().contains(&q)
                    || u.urls.iter().any(|u| u.to_lowercase().contains(&q))
            })
            .collect()
    }
}