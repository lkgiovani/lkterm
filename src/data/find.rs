//! Finds names by a part of them, for the command palette.

/// The positions of the names that have every word of `query`, the best
/// first. Case and accents do not matter. An empty query gives all names.
pub fn rank(query: &str, names: &[String]) -> Vec<usize> {
    let query = plain(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<(usize, usize)> = names
        .iter()
        .enumerate()
        .filter_map(|(index, name)| Some((score(&words, &plain(name))?, index)))
        .collect();
    found.sort_unstable();

    found.into_iter().map(|(_, index)| index).collect()
}

/// A lower score is better: a word at the start of the name, then at the
/// start of a word of it, then inside a word.
fn score(words: &[&str], name: &str) -> Option<usize> {
    words
        .iter()
        .map(|word| {
            name.match_indices(word)
                .map(|(at, _)| match name[..at].chars().next_back() {
                    None => 0,
                    Some(before) if !before.is_alphanumeric() => 1,
                    Some(_) => 2,
                })
                .min()
        })
        .sum()
}

/// Lower case, without the accents of Portuguese.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'ê' | 'è' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(query: &str, names: &[&'a str]) -> Vec<&'a str> {
        let owned: Vec<String> = names.iter().map(|name| name.to_string()).collect();

        rank(query, &owned)
            .into_iter()
            .map(|index| names[index])
            .collect()
    }

    #[test]
    fn words_match_in_any_order_without_accents() {
        let names = ["Configurações", "Dividir à direita", "Dividir abaixo"];

        assert_eq!(find("configuracoes", &names), ["Configurações"]);
        assert_eq!(find("direita div", &names), ["Dividir à direita"]);
        assert_eq!(find("", &names), names);
        assert!(find("dividir xyz", &names).is_empty());
    }

    #[test]
    fn the_start_of_a_name_comes_first() {
        assert_eq!(
            find("api", &["rapida", "web api", "api"]),
            ["api", "web api", "rapida"]
        );
    }
}
