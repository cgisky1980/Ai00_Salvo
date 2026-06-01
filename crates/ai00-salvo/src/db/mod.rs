pub mod migrations;

use rusqlite::Connection;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::models::user::{Role, User};

pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn new(db_path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub async fn create_user(&self, user: &User) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO users (id, username, password_hash, role, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                user.id,
                user.username,
                user.password_hash,
                user.role.as_str(),
                user.created_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub async fn find_user_by_username(&self, username: &str) -> anyhow::Result<Option<User>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, username, password_hash, role, created_at FROM users WHERE username = ?1",
        )?;
        let mut rows = stmt.query_map(rusqlite::params![username], |row| {
            let role_str: String = row.get(3)?;
            Ok(User {
                id: row.get(0)?,
                username: row.get(1)?,
                password_hash: row.get(2)?,
                role: Role::from_str(&role_str).unwrap_or(Role::Viewer),
                created_at: chrono::DateTime::parse_from_rfc3339(&row.get::<_, String>(4)?)
                    .map(|dt| dt.with_timezone(&chrono::Utc))
                    .unwrap_or_else(|_| chrono::Utc::now()),
            })
        })?;
        match rows.next() {
            Some(Ok(user)) => Ok(Some(user)),
            Some(Err(e)) => Err(e.into()),
            None => Ok(None),
        }
    }

    pub async fn list_users(&self) -> anyhow::Result<Vec<User>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, username, password_hash, role, created_at FROM users ORDER BY created_at",
        )?;
        let rows = stmt.query_map([], |row| {
            let role_str: String = row.get(3)?;
            Ok(User {
                id: row.get(0)?,
                username: row.get(1)?,
                password_hash: row.get(2)?,
                role: Role::from_str(&role_str).unwrap_or(Role::Viewer),
                created_at: chrono::DateTime::parse_from_rfc3339(&row.get::<_, String>(4)?)
                    .map(|dt| dt.with_timezone(&chrono::Utc))
                    .unwrap_or_else(|_| chrono::Utc::now()),
            })
        })?;
        let mut users = Vec::new();
        for row in rows {
            users.push(row?);
        }
        Ok(users)
    }

    pub async fn update_password(&self, username: &str, new_hash: &str) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        let affected = conn.execute(
            "UPDATE users SET password_hash = ?1 WHERE username = ?2",
            rusqlite::params![new_hash, username],
        )?;
        Ok(affected > 0)
    }

    pub async fn add_to_blacklist(&self, token_hash: &str, expires_at: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO token_blacklist (token_hash, expires_at) VALUES (?1, ?2)",
            rusqlite::params![token_hash, expires_at],
        )?;
        Ok(())
    }

    pub async fn is_blacklisted(&self, token_hash: &str) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM token_blacklist WHERE token_hash = ?1 AND expires_at > datetime('now')",
            rusqlite::params![token_hash],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub async fn cleanup_blacklist(&self) -> anyhow::Result<usize> {
        let conn = self.conn.lock().await;
        let affected = conn.execute(
            "DELETE FROM token_blacklist WHERE expires_at <= datetime('now')",
            [],
        )?;
        Ok(affected)
    }
}