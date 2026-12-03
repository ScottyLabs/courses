//! Publish search projections once, before the immutable browser snapshots are copied.
use anyhow::Result;
use rusqlite::Transaction;

pub(super) fn build(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(include_str!("../../catalog/search.sql"))?;
    tx.execute_batch(include_str!("../../catalog/fce-search.sql"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{Connection, params};
    use serde_json::{Value, json};

    #[test]
    fn windows_preserve_response_weights_missing_metrics_and_season_selection() {
        let mut db = Connection::open_in_memory().unwrap();
        let tx = db.transaction().unwrap();
        tx.execute_batch(include_str!("../../catalog/schema.sql"))
            .unwrap();
        for (index, (term, responses, rating, hours, college)) in [
            ("F26", 10, Some(2.), Some(5.), "SCS"),
            ("S26", 90, Some(4.), Some(15.), "SCS"),
            ("M25", 0, Some(5.), Some(25.), "SCS"),
            ("F24", 100, Some(1.), Some(2.), "SCS"),
            ("F26", 200, Some(1.), Some(1.), "Teaching Assistants"),
            ("F26", 10, None, Some(8.), "SCS"),
        ]
        .into_iter()
        .enumerate()
        {
            let code = if index == 5 { "15-200" } else { "15-100" };
            tx.execute("INSERT INTO catalog_fces VALUES(?,?,?,?,?,?)", params![index as i64,code,term,"A","Test",json!({"n_responses":responses,"overall_course":rating,"hrs_per_week":hours,"college":college}).to_string()]).unwrap();
        }
        build(&tx).unwrap();
        let metrics = |semesters, seasons, code: &str| {
            tx.query_row(
            "SELECT rating,hours,terms_json FROM catalog_fce_aggregates WHERE semesters=? AND seasons=? AND course_code=?",
            params![semesters,seasons,code], |row| Ok((row.get::<_,Option<f64>>(0)?,row.get::<_,Option<f64>>(1)?,row.get::<_,String>(2)?))
        ).unwrap()
        };
        let (rating, hours, terms) = metrics(2, 7, "15-100");
        assert_eq!(rating, Some(3.8));
        assert_eq!(hours, Some(14.));
        assert_eq!(
            serde_json::from_str::<Value>(&terms).unwrap(),
            json!(["F26", "S26"])
        );
        assert!((metrics(0, 7, "15-100").0.unwrap() - 2.4).abs() < 1e-12);
        assert!((metrics(2, 4, "15-100").0.unwrap() - 12. / 11.).abs() < 1e-12);
        assert_eq!(metrics(2, 7, "15-200").0, None);
        assert_eq!(metrics(2, 7, "15-200").1, Some(8.));
        let plan: Vec<String> = tx.prepare("EXPLAIN QUERY PLAN SELECT course_code FROM catalog_fce_aggregates WHERE semesters=2 AND seasons=7 AND rating BETWEEN 3 AND 4")
            .unwrap().query_map([],|row|row.get(3)).unwrap().collect::<Result<_,_>>().unwrap();
        assert!(
            plan.iter().any(|line| line.contains("fce_rating_window")
                && line.contains("rating>?")
                && line.contains("rating<?")),
            "{plan:?}"
        );
    }

    #[test]
    fn public_projection_has_no_private_aggregates_and_one_fts_document_per_course() {
        let mut db = Connection::open_in_memory().unwrap();
        let tx = db.transaction().unwrap();
        tx.execute_batch(include_str!("../../catalog/schema.sql"))
            .unwrap();
        for term in ["", "F26", "S26"] {
            tx.execute("INSERT INTO catalog_courses(term_id,code,name,description,department,pagerank) VALUES(?,'15-112','Programming','Learn programming','15',1)",[term]).unwrap();
        }
        build(&tx).unwrap();
        assert_eq!(
            tx.query_row("SELECT count(*) FROM catalog_search", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            tx.query_row("SELECT count(*) FROM catalog_fce_aggregates", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            tx.query_row(
                "SELECT code FROM catalog_search WHERE catalog_search MATCH '15112*'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "15-112"
        );
        assert_eq!(
            tx.query_row(
                "SELECT code FROM catalog_search WHERE catalog_search MATCH '112*'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "15-112"
        );
    }
}
