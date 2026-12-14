//! Bounded, authenticated lookup of the private site's profile directory.
use super::*;

fn normalized(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Edit distance including adjacent transpositions (e.g. alcie -> alice).
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<_> = a.chars().collect();
    let b: Vec<_> = b.chars().collect();
    let mut before = vec![0; b.len() + 1];
    let mut previous: Vec<_> = (0..=b.len()).collect();
    for (i, ch) in a.iter().enumerate() {
        let mut current = vec![i + 1];
        for (j, other) in b.iter().enumerate() {
            let mut cost = (current[j] + 1)
                .min(previous[j + 1] + 1)
                .min(previous[j] + usize::from(ch != other));
            if i > 0 && j > 0 && a[i] == b[j - 1] && a[i - 1] == b[j] {
                cost = cost.min(before[j - 1] + 1);
            }
            current.push(cost);
        }
        before = previous;
        previous = current;
    }
    previous[b.len()]
}

fn fuzzy(token: &str, word: &str) -> bool {
    let length = token.chars().count();
    let tolerance = if length >= 7 {
        2
    } else {
        usize::from(length >= 3)
    };
    tolerance > 0
        && length.abs_diff(word.chars().count()) <= tolerance
        && distance(token, word) <= tolerance
}

fn score(query: &str, id: &str, name: &str) -> Option<u16> {
    let compact = normalized(query);
    let id = normalized(id);
    let name = name.to_lowercase();
    if id == compact {
        return Some(1000);
    }
    if name == query {
        return Some(950);
    }
    if id.starts_with(&compact) {
        return Some(850);
    }
    if name.starts_with(query) {
        return Some(800);
    }
    if id.contains(&compact) || name.contains(query) {
        return Some(700);
    }
    let words: Vec<_> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let tokens: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if tokens
        .iter()
        .all(|token| words.iter().any(|word| word.starts_with(token)))
    {
        return Some(600);
    }
    if fuzzy(&compact, &id)
        || tokens.iter().all(|token| {
            words
                .iter()
                .any(|word| word.starts_with(token) || fuzzy(token, word))
        })
    {
        return Some(300);
    }
    None
}

pub async fn search_friends(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    let user = require(user)?;
    let query = q
        .get("q")
        .map(|q| q.trim().to_lowercase())
        .unwrap_or_default();
    if query.chars().count() > 80 || query.split_whitespace().count() > 8 {
        return Err(bad("Use at most 80 characters and 8 search words"));
    }
    if normalized(&query).chars().count() < 2 {
        return Ok(Json(json!([])));
    }
    register_user(&b, &user)?;
    let candidates = {
        let db = user_db(&b)?;
        let mut stmt = db.prepare("SELECT p.andrew_id,p.name,CASE WHEN f.accepted=1 THEN 'accepted' WHEN f.requester=? THEN 'outgoing' WHEN f.recipient=? THEN 'incoming' END FROM profiles p LEFT JOIN friendships f ON (f.requester=? AND f.recipient=p.subject) OR (f.recipient=? AND f.requester=p.subject) WHERE p.subject<>?")?;
        stmt.query_map(
            params![
                user.subject,
                user.subject,
                user.subject,
                user.subject,
                user.subject
            ],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?
    };
    let mut matches: Vec<_> = candidates
        .into_iter()
        .filter_map(|(id, name, status)| {
            score(&query, &id, &name).map(|rank| (rank, id, name, status))
        })
        .collect();
    matches.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok(Json(json!(
        matches
            .into_iter()
            .take(8)
            .map(|(_, id, name, status)| { json!({"andrew_id":id,"name":name,"status":status}) })
            .collect::<Vec<_>>()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranks_exact_partial_reordered_and_misspelled_names_and_ids() {
        for query in ["etash", "jhanji et", "etahs jhanji", "jhanj", "etasj"] {
            assert!(score(query, "etashj", "Etash Jhanji").is_some(), "{query}");
        }
        assert!(
            score("etashj", "etashj", "Etash Jhanji")
                > score("etashj", "etashjr", "Another Person")
        );
        assert!(score("unrelated", "etashj", "Etash Jhanji").is_none());
        assert_eq!(distance("alcie", "alice"), 1);
    }
}
