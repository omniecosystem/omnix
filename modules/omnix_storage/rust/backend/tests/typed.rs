#![cfg(feature = "sqlite")]

use omnix_storage::{RelationalStore, SqlError, SqlStatement, SqlValue};

#[test]
fn bound_values_survive_backup_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("app.db")).unwrap();
    let params = vec![
        SqlValue::Integer(i64::MAX),
        SqlValue::Text("it's bound".into()),
        SqlValue::Blob(vec![0, 255]),
        SqlValue::Null,
        SqlValue::Real(0.25),
    ];
    let results = db
        .batch(&[
            SqlStatement::execute("CREATE TABLE data(a,b,c,d,e)", vec![]),
            SqlStatement::execute("INSERT INTO data VALUES(?,?,?,?,?)", params.clone()),
        ])
        .unwrap();
    assert_eq!(results[1].changed, 1);
    let backup = dir.path().join("backup.db");
    db.backup(&backup).unwrap();
    assert!(matches!(db.backup(&backup), Err(SqlError::Io(_))));
    let mut copy = RelationalStore::open_read_only(&backup).unwrap();
    let rows = copy
        .query("SELECT * FROM data WHERE a=?", &params[..1])
        .unwrap()
        .rows;
    assert_eq!(rows, vec![params]);
    assert!(copy
        .batch(&[SqlStatement::execute("DELETE FROM data", vec![])])
        .is_err());
}

#[test]
fn failed_write_rolls_back_and_connection_remains_usable() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = RelationalStore::open(&dir.path().join("test.db")).unwrap();
    db.batch(&[SqlStatement::execute(
        "CREATE TABLE items(id INTEGER PRIMARY KEY)",
        vec![],
    )])
    .unwrap();
    let insert = || SqlStatement::execute("INSERT INTO items VALUES (1)", vec![]);
    assert!(matches!(
        db.batch(&[insert(), insert()]),
        Err(SqlError::Database(_))
    ));
    assert!(db
        .query("SELECT * FROM items", &[])
        .unwrap()
        .rows
        .is_empty());
    assert!(db.read_batch(&[insert()]).is_err());
    assert!(db.query("DELETE FROM items", &[]).is_err());
    assert!(matches!(
        db.read_batch(&[
            SqlStatement::query("SELECT 1 UNION ALL SELECT 2", vec![]).with_row_limit(1)
        ]),
        Err(SqlError::RowLimitExceeded)
    ));
    db.batch(&[insert()]).unwrap();
    assert_eq!(db.query("SELECT id FROM items", &[]).unwrap().rows.len(), 1);
}
