use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use rand::RngCore;

const NONCE_LEN: usize = 12;

/// Шифрует данные AES-256-GCM. Возвращает (nonce, ciphertext).
pub fn encrypt_file(plaintext: &[u8]) -> (Vec<u8>, Vec<u8>) {
    // Генерируем случайный 256-битный ключ (в реальности ключ хранится отдельно)
    let mut key_bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut key_bytes);
    let cipher = Aes256Gcm::new_from_slice(&key_bytes).expect("valid key size");

    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .expect("encryption failed");

    // Возвращаем nonce + ciphertext (ключ должен быть сохранён отдельно!)
    (nonce_bytes.to_vec(), ciphertext)
}

/// Расшифровывает данные, используя nonce и ключ.
pub fn decrypt_file(nonce_bytes: &[u8], ciphertext: &[u8], key_bytes: &[u8; 32]) -> Vec<u8> {
    let cipher = Aes256Gcm::new_from_slice(key_bytes).expect("valid key size");
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, ciphertext)
        .expect("decryption failed")
}
