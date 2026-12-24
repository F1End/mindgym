pub fn pairs_from_query(query: &str) -> Vec<(String, String)> {
    query
        .trim_start_matches('?')
        .split('&')
        .filter(|part| !part.is_empty())
        .filter_map(|part| {
            let (key, value) = part.split_once('=')?;
            Some((key.to_string(), value.to_string()))
        })
        .collect()
}

pub fn encode_pairs(pairs: &[(String, String)]) -> String {
    let params = web_sys::UrlSearchParams::new().expect("UrlSearchParams unavailable");
    for (key, value) in pairs {
        params.append(key, value);
    }
    params.to_string().into()
}
