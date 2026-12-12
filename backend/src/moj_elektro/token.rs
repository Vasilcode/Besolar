use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct TokenKey(std::sync::Arc<LessSafeKey>);

impl TokenKey {
    pub fn from_env() -> Result<Option<Self>, String> {
        let value = match std::env::var("MOJ_ELEKTRO_ENCRYPTION_KEY") {
            Err(std::env::VarError::NotPresent) => return Ok(None),
            Ok(value) if value.is_empty() => return Ok(None),
            Ok(value) => Zeroizing::new(value),
            Err(_) => return Err("MOJ_ELEKTRO_ENCRYPTION_KEY ni veljavno besedilo.".into()),
        };
        Self::from_hex(&value).map(Some)
    }

    pub(super) fn from_hex(value: &str) -> Result<Self, String> {
        let mut key = Zeroizing::new([0; 32]);
        let invalid =
            || "MOJ_ELEKTRO_ENCRYPTION_KEY mora vsebovati 64 šestnajstiških znakov.".to_owned();
        hex::decode_to_slice(value, key.as_mut()).map_err(|_| invalid())?;
        let key = UnboundKey::new(&AES_256_GCM, key.as_ref()).map_err(|_| invalid())?;
        Ok(Self(std::sync::Arc::new(LessSafeKey::new(key))))
    }

    pub fn seal(&self, meter_id: u32, token: &[u8]) -> Result<Vec<u8>, ()> {
        let mut nonce = [0; NONCE_LEN];
        SystemRandom::new().fill(&mut nonce).map_err(|_| ())?;
        let mut encrypted = token.to_vec();
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(meter_id.to_be_bytes()),
                &mut encrypted,
            )
            .map_err(|_| ())?;
        Ok([nonce.as_slice(), &encrypted].concat())
    }

    pub fn open(&self, meter_id: u32, token: &[u8]) -> Result<Zeroizing<Vec<u8>>, ()> {
        let nonce =
            Nonce::try_assume_unique_for_key(token.get(..NONCE_LEN).ok_or(())?).map_err(|_| ())?;
        let mut data = Zeroizing::new(token[NONCE_LEN..].to_vec());
        let decrypted_len = self
            .0
            .open_in_place(nonce, Aad::from(meter_id.to_be_bytes()), &mut data)
            .map_err(|_| ())?
            .len();
        data.truncate(decrypted_len);
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_tokens_use_fresh_nonces_and_are_bound_to_the_meter() {
        let key = TokenKey::from_hex(&"12".repeat(32)).unwrap();
        let value = b"token-for-tests";
        let sealed = key.seal(5, value).unwrap();
        assert_ne!(sealed, key.seal(5, value).unwrap());
        assert_ne!(&sealed[..value.len()], value);
        assert_eq!(key.open(5, &sealed).unwrap().as_slice(), value);
        assert!(key.open(6, &sealed).is_err());
    }
}
