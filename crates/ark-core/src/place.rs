//! "Where would this go?": given a feature in plain words, rank the files (and the
//! function in each) where it most likely belongs. Words are matched against path
//! segments, cluster names and function names, weighted by how rare each word is in
//! the project, so "rate limit login" lands next to `login`, not in every file that
//! says `user`. Deterministic and offline; every pick says which words matched.

use std::collections::{BTreeSet, HashMap};

use ark_schema::SystemArchitectureGraph;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spot {
    /// `file:` id of the file.
    pub file: String,
    pub path: String,
    /// The best-matching function in the file, if any word hit one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near_name: Option<String>,
    /// Higher is better; only comparable within one call.
    pub score: f64,
    /// The words that matched, for the "why".
    pub matched: Vec<String>,
}

const STOP: &[&str] = &[
    "a", "an", "and", "the", "to", "of", "in", "on", "for", "with", "when", "add", "new", "make",
    "should", "it", "is", "be", "that", "this", "from", "by", "or", "so", "we", "i", "can", "my",
    "let", "lets", "allow", "support", "feature", "src", "lib", "index", "mod", "main", "rs", "ts",
    "tsx", "js", "jsx", "py", "go", "fn", "get", "set",
];

/// Lower-case word stems from free text or an identifier (`rateLimit`, `rate_limit`,
/// `rate-limit.ts` all give `rate`, `limit`).
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if cur.len() > 1 {
            let w = stem(&cur.to_lowercase());
            if !STOP.contains(&w.as_str()) {
                out.push(w);
            }
        }
        cur.clear();
    };
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            if ch.is_uppercase() && prev_lower {
                flush(&mut cur, &mut out);
            }
            prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
            cur.push(ch);
        } else {
            flush(&mut cur, &mut out);
            prev_lower = false;
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn stem(w: &str) -> String {
    for suf in ["ing", "ers", "er", "ed", "es", "s"] {
        if w.len() > suf.len() + 2 {
            if let Some(b) = w.strip_suffix(suf) {
                return b.to_owned();
            }
        }
    }
    w.to_owned()
}

/// Up to `limit` files where `feature` most likely belongs, best first.
pub fn suggest(g: &SystemArchitectureGraph, feature: &str, limit: usize) -> Vec<Spot> {
    let want: BTreeSet<String> = words(feature).into_iter().collect();
    if want.is_empty() {
        return Vec::new();
    }
    struct Doc<'a> {
        id: &'a str,
        path: &'a str,
        place: BTreeSet<String>,
        fns: Vec<(&'a str, &'a str, BTreeSet<String>)>,
        size: usize,
    }
    let docs: Vec<Doc> = g
        .tiers
        .iter()
        .flat_map(|t| &t.clusters)
        .flat_map(|c| c.files.iter().map(move |f| (c, f)))
        .map(|(c, f)| {
            let mut place: BTreeSet<String> = words(&f.path).into_iter().collect();
            place.extend(words(&c.name));
            Doc {
                id: &f.id,
                path: &f.path,
                place,
                fns: f
                    .functions
                    .iter()
                    .map(|x| {
                        (
                            x.id.as_str(),
                            x.name.as_str(),
                            words(&x.name).into_iter().collect(),
                        )
                    })
                    .collect(),
                size: f.functions.len(),
            }
        })
        .collect();
    // Document frequency: in how many files a word appears at all.
    let mut df: HashMap<&str, usize> = HashMap::new();
    for d in &docs {
        let mut seen: BTreeSet<&str> = d.place.iter().map(String::as_str).collect();
        for (_, _, w) in &d.fns {
            seen.extend(w.iter().map(String::as_str));
        }
        for w in seen {
            *df.entry(w).or_default() += 1;
        }
    }
    let n = docs.len().max(1) as f64;
    let idf = |w: &str| (1.0 + n / (1.0 + *df.get(w).unwrap_or(&0) as f64)).ln();

    let mut spots: Vec<Spot> = docs
        .iter()
        .filter_map(|d| {
            let mut matched = BTreeSet::new();
            let mut score = 0.0;
            for w in &want {
                if d.place.contains(w) {
                    score += 1.5 * idf(w);
                    matched.insert(w.clone());
                }
            }
            let best = d
                .fns
                .iter()
                .map(|(id, name, ws)| {
                    let hit: Vec<&String> = want.iter().filter(|w| ws.contains(*w)).collect();
                    (hit.iter().map(|w| idf(w)).sum::<f64>(), id, name, hit)
                })
                .filter(|b| b.0 > 0.0)
                .max_by(|a, b| a.0.total_cmp(&b.0).then_with(|| b.1.cmp(a.1)));
            let (near, near_name) = match best {
                Some((s, id, name, hit)) => {
                    score += 2.0 * s;
                    matched.extend(hit.into_iter().cloned());
                    (Some((*id).to_owned()), Some((*name).to_owned()))
                }
                None => (None, None),
            };
            if score <= 0.0 {
                return None;
            }
            // Gently prefer focused files over grab-bags.
            score /= 1.0 + (d.size as f64).ln_1p() * 0.15;
            Some(Spot {
                file: d.id.to_owned(),
                path: d.path.to_owned(),
                near,
                near_name,
                score: (score * 1000.0).round() / 1000.0,
                matched: matched.into_iter().collect(),
            })
        })
        .collect();
    spots.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.path.cmp(&b.path))
    });
    spots.truncate(limit);
    spots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_identifiers_and_drops_noise() {
        assert_eq!(
            words("rateLimit for the login_handler"),
            vec!["rate", "limit", "login", "handl"]
        );
        assert_eq!(words("src/auth/session.ts"), vec!["auth", "session"]);
    }

    #[test]
    fn rare_words_pick_the_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src/auth")).unwrap();
        std::fs::write(
            dir.path().join("src/auth/login.ts"),
            "export function login(user: string) { return user; }\nexport function logout(user: string) { return user; }\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("src/user.ts"),
            "export function loadUser(id: string) { return id; }\nexport function saveUser(id: string) { return id; }\n",
        )
        .unwrap();
        let opts = crate::Options {
            no_cache: true,
            ..crate::Options::default()
        };
        let (g, _) = crate::analyze(dir.path(), &opts, &|_| {}).unwrap();
        let s = suggest(&g, "rate limit failed login attempts per user", 3);
        assert_eq!(s[0].path, "src/auth/login.ts");
        assert_eq!(s[0].near_name.as_deref(), Some("login"));
        assert!(s[0].matched.contains(&"login".to_owned()));
        assert!(suggest(&g, "the and of", 3).is_empty());
    }
}
