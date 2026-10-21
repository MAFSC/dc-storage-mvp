use reed_solomon_erasure::galois_8::ReedSolomon;

/// Разбивает данные на data_shards + parity_shards.
/// Возвращает вектор шардов.
pub fn split_into_shards(
    data: &[u8],
    data_shards: usize,
    parity_shards: usize,
) -> Vec<Vec<u8>> {
    let r = ReedSolomon::new(data_shards, parity_shards).expect("valid params");
    let shard_len = (data.len() + data_shards - 1) / data_shards;

    // Дополняем данные до кратного размера
    let mut padded = data.to_vec();
    padded.resize(shard_len * data_shards, 0);

    // Нарезаем на data-шарды
    let mut shards: Vec<Vec<u8>> = padded
        .chunks(shard_len)
        .map(|c| c.to_vec())
        .collect();

    // Добавляем пустые parity-шарды
    for _ in 0..parity_shards {
        shards.push(vec![0u8; shard_len]);
    }

    // Кодируем
    r.encode(&mut shards).expect("encoding failed");
    shards
}

/// Восстанавливает данные из шардов (некоторые могут быть None).
pub fn reconstruct_from_shards(
    mut shards: Vec<Option<Vec<u8>>>,
    data_shards: usize,
    parity_shards: usize,
) -> Vec<u8> {
    let r = ReedSolomon::new(data_shards, parity_shards).expect("valid params");
    r.reconstruct(&mut shards).expect("reconstruction failed");

    // Склеиваем data-шарды
    let mut result = Vec::new();
    for i in 0..data_shards {
        result.extend_from_slice(shards[i].as_ref().unwrap());
    }
    result
}
