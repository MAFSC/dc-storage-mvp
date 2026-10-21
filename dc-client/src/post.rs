// src/post.rs
use sha2::{Digest, Sha256};

/// Строит Merkle-дерево из блоков по 32 байта. Возвращает корень и все пути.
pub fn build_merkle_tree(data: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    // Разбиваем на блоки по 32 байта, дополняем последний
    let mut leaves: Vec<Vec<u8>> = data
        .chunks(32)
        .map(|c| {
            let mut block = c.to_vec();
            block.resize(32, 0);
            block
        })
        .collect();

    if leaves.is_empty() {
        leaves.push(vec![0u8; 32]);
    }

    // Строим дерево (упрощённо: каждый уровень хеширует пары)
    let mut tree = leaves.clone();
    let mut level_sizes = vec![leaves.len()];

    while tree.len() > 1 {
        let mut next = Vec::new();
        for chunk in tree.chunks(2) {
            let mut hasher = Sha256::new();
            hasher.update(&chunk[0]);
            if chunk.len() > 1 {
                hasher.update(&chunk[1]);
            } else {
                hasher.update(&chunk[0]); // дублируем последний
            }
            next.push(hasher.finalize().to_vec());
        }
        tree = next;
        level_sizes.push(tree.len());
    }

    (tree[0].clone(), leaves)
}

/// Генерирует случайный челлендж: индекс блока.
pub fn generate_challenge(num_blocks: usize) -> usize {
    use rand::Rng;
    rand::thread_rng().gen_range(0..num_blocks)
}

/// Узел отвечает на челлендж: возвращает данные блока и Merkle-путь.
/// (В реальности узел хранит дерево и может быстро достать путь.)
pub fn respond_to_challenge(data: &[u8], block_index: usize) -> (Vec<u8>, Vec<Vec<u8>>) {
    let (_root, leaves) = build_merkle_tree(data);
    // Упрощённо: путь не строим, только возвращаем блок.
    // Для полноценной проверки нужно реализовать построение пути.
    (leaves[block_index].clone(), vec![])
}
