use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use rand_core::{OsRng, RngCore};

pub const COOKIE: &str = "minipaas_session";
const TTL: Duration = Duration::from_secs(8 * 3600);

/// PHC string for MINIPAAS_ADMIN_HASH (printed by `minipaas hash-password`)
pub fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("argon2 hash")
        .to_string()
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| {
        Argon2::default()
            .verify_password(password.as_bytes(), &h)
            .is_ok()
    })
}

/// Logged-in browser sessions: random token -> expiry.
// ponytail: in memory, so a restart logs the admin out; persist in SQLite if that annoys
#[derive(Default)]
pub struct Sessions(Mutex<HashMap<String, Instant>>);

impl Sessions {
    pub fn create(&self) -> String {
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.0
            .lock()
            .unwrap()
            .insert(token.clone(), Instant::now() + TTL);
        token
    }

    pub fn valid(&self, token: &str) -> bool {
        let mut map = self.0.lock().unwrap();
        map.retain(|_, expires| *expires > Instant::now());
        map.contains_key(token)
    }

    pub fn remove(&self, token: &str) {
        self.0.lock().unwrap().remove(token);
    }
}

/// Value of our session cookie in a `Cookie:` header
pub fn token_from_cookie(header: &str) -> Option<&str> {
    header
        .split(';')
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_verifies_and_sessions_expire_on_remove() {
        let hash = hash_password("s3cret");
        assert!(verify_password(&hash, "s3cret"));
        assert!(!verify_password(&hash, "wrong"));
        assert!(!verify_password("not a phc string", "s3cret"));

        let s = Sessions::default();
        let t = s.create();
        assert_eq!(t.len(), 64);
        assert!(s.valid(&t));
        s.remove(&t);
        assert!(!s.valid(&t));

        assert_eq!(
            token_from_cookie("a=1; minipaas_session=abc; b=2"),
            Some("abc")
        );
        assert_eq!(token_from_cookie("a=1"), None);
    }
}
