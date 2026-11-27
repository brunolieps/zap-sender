use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use chrono::Local;
use rusqlite::{Connection, params};

use crate::wa::data_dir;

#[derive(Debug, Clone)]
pub struct Campaign {
    pub id: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub status: String,
    pub total: i64,
    pub sent: i64,
    pub failed: i64,
    pub skipped: i64,
}

#[derive(Debug, Clone)]
pub struct MessageRecord {
    pub id: i64,
    pub campaign_id: i64,
    pub phone: String,
    pub name: Option<String>,
    pub status: String,
    pub detail: Option<String>,
    pub created_at: String,
}

pub struct Store {
    conn: Connection,
}

fn now() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl Store {
    pub fn open() -> Result<Self> {
        let path = data_dir().join("zap.db");
        let conn = Connection::open(path).context("abrir zap.db")?;
        Self::setup(conn)
    }

    pub fn in_memory() -> Result<Self> {
        Self::setup(Connection::open_in_memory().context("banco em memória")?)
    }

    fn setup(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS campaigns (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 started_at TEXT NOT NULL,
                 finished_at TEXT,
                 status TEXT NOT NULL,
                 total INTEGER NOT NULL,
                 sent INTEGER NOT NULL DEFAULT 0,
                 failed INTEGER NOT NULL DEFAULT 0,
                 skipped INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS messages (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 campaign_id INTEGER NOT NULL REFERENCES campaigns(id),
                 phone TEXT NOT NULL,
                 name TEXT,
                 status TEXT NOT NULL,
                 detail TEXT,
                 created_at TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS messages_campaign ON messages(campaign_id);
             CREATE TABLE IF NOT EXISTS opt_outs (
                 phone TEXT PRIMARY KEY,
                 created_at TEXT NOT NULL
             );",
        )
        .context("criar tabelas")?;

        let store = Self { conn };
        store.recover_unfinished()?;
        Ok(store)
    }

    /// App fechado no meio de uma fila: fecha a campanha com o que já foi registrado.
    fn recover_unfinished(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE campaigns
                SET finished_at = ?1,
                    status = 'cancelada',
                    sent = (SELECT COUNT(*) FROM messages WHERE campaign_id = campaigns.id AND status = 'enviado'),
                    failed = (SELECT COUNT(*) FROM messages WHERE campaign_id = campaigns.id AND status = 'falhou'),
                    skipped = (SELECT COUNT(*) FROM messages WHERE campaign_id = campaigns.id AND status = 'sem WhatsApp')
              WHERE status = 'rodando'",
            params![now()],
        )?;
        Ok(())
    }

    pub fn start_campaign(&self, total: usize) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO campaigns (started_at, status, total) VALUES (?1, 'rodando', ?2)",
            params![now(), total as i64],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn finish_campaign(
        &self,
        id: i64,
        status: &str,
        sent: i64,
        failed: i64,
        skipped: i64,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE campaigns
                SET finished_at = ?2, status = ?3, sent = ?4, failed = ?5, skipped = ?6
              WHERE id = ?1",
            params![id, now(), status, sent, failed, skipped],
        )?;
        Ok(())
    }

    pub fn record_message(
        &self,
        campaign_id: i64,
        phone: &str,
        name: Option<&str>,
        status: &str,
        detail: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO messages (campaign_id, phone, name, status, detail, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![campaign_id, phone, name, status, detail, now()],
        )?;
        Ok(())
    }

    pub fn list_campaigns(&self) -> Result<Vec<Campaign>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, started_at, finished_at, status, total, sent, failed, skipped
               FROM campaigns ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Campaign {
                id: row.get(0)?,
                started_at: row.get(1)?,
                finished_at: row.get(2)?,
                status: row.get(3)?,
                total: row.get(4)?,
                sent: row.get(5)?,
                failed: row.get(6)?,
                skipped: row.get(7)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
    }

    pub fn list_messages(&self, campaign_id: i64) -> Result<Vec<MessageRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, campaign_id, phone, name, status, detail, created_at
               FROM messages WHERE campaign_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![campaign_id], |row| {
            Ok(MessageRecord {
                id: row.get(0)?,
                campaign_id: row.get(1)?,
                phone: row.get(2)?,
                name: row.get(3)?,
                status: row.get(4)?,
                detail: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
    }

    /// Envios concluídos hoje (o limite diário vale também entre sessões).
    pub fn sent_today(&self) -> Result<usize> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM messages
              WHERE status = 'enviado' AND substr(created_at, 1, 10) = ?1",
            params![today],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    pub fn opt_outs(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare("SELECT phone FROM opt_outs")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<HashSet<_>>>()
            .map_err(Into::into)
    }

    pub fn add_opt_out(&self, phone: &str) -> Result<bool> {
        Ok(self.conn.execute(
            "INSERT OR IGNORE INTO opt_outs (phone, created_at) VALUES (?1, ?2)",
            params![phone, now()],
        )? > 0)
    }

    pub fn remove_opt_out(&self, phone: &str) -> Result<()> {
        self.conn.execute("DELETE FROM opt_outs WHERE phone = ?1", params![phone])?;
        Ok(())
    }

    pub fn export_csv(&self, path: &Path) -> Result<usize> {
        let file = std::fs::File::create(path).with_context(|| format!("criar {}", path.display()))?;
        let mut writer = std::io::BufWriter::new(file);

        writeln!(writer, "campanha_id,enviado_em,nome,numero,status,detalhe")?;

        let mut stmt = self.conn.prepare(
            "SELECT campaign_id, created_at, name, phone, status, detail
               FROM messages ORDER BY id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;

        let mut count = 0;
        for row in rows {
            let (campaign, created, name, phone, status, detail) = row?;
            writeln!(
                writer,
                "{},{},{},{},{},{}",
                campaign,
                csv_field(&created),
                csv_field(name.as_deref().unwrap_or("")),
                csv_field(&phone),
                csv_field(&status),
                csv_field(detail.as_deref().unwrap_or(""))
            )?;
            count += 1;
        }

        writer.flush()?;
        Ok(count)
    }
}

fn csv_field(value: &str) -> String {
    if value.contains(|c: char| matches!(c, ',' | '"' | '\n' | '\r')) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campanha_e_mensagens() -> Result<()> {
        let store = Store::in_memory()?;
        let id = store.start_campaign(2)?;
        store.record_message(id, "5561982891277", Some("Bruno"), "enviado", Some("id-1"))?;
        store.record_message(id, "5561900000000", None, "sem WhatsApp", None)?;
        store.finish_campaign(id, "concluida", 1, 0, 1)?;

        let campaigns = store.list_campaigns()?;
        assert_eq!(campaigns.len(), 1);
        assert_eq!(campaigns[0].status, "concluida");
        assert_eq!(campaigns[0].sent, 1);
        assert_eq!(campaigns[0].skipped, 1);

        let messages = store.list_messages(id)?;
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].name.as_deref(), Some("Bruno"));
        Ok(())
    }

    #[test]
    fn recupera_campanha_interrompida() -> Result<()> {
        let store = Store::in_memory()?;
        let id = store.start_campaign(2)?;
        store.record_message(id, "5561982891277", None, "enviado", None)?;
        store.recover_unfinished()?;

        let campaigns = store.list_campaigns()?;
        assert_eq!(campaigns[0].status, "cancelada");
        assert_eq!(campaigns[0].sent, 1);
        Ok(())
    }

    #[test]
    fn conta_enviados_de_hoje() -> Result<()> {
        let store = Store::in_memory()?;
        let id = store.start_campaign(1)?;
        store.record_message(id, "5561982891277", None, "enviado", None)?;
        store.record_message(id, "5561900000000", None, "sem WhatsApp", None)?;
        assert_eq!(store.sent_today()?, 1);
        Ok(())
    }

    #[test]
    fn opt_out() -> Result<()> {
        let store = Store::in_memory()?;
        assert!(store.add_opt_out("5561982891277")?);
        assert!(!store.add_opt_out("5561982891277")?);
        assert!(store.opt_outs()?.contains("5561982891277"));
        store.remove_opt_out("5561982891277")?;
        assert!(store.opt_outs()?.is_empty());
        Ok(())
    }

    #[test]
    fn exporta_csv() -> Result<()> {
        let store = Store::in_memory()?;
        let id = store.start_campaign(1)?;
        store.record_message(id, "5561982891277", Some("Bruno, Jr."), "enviado", Some("id-1"))?;

        let path = std::env::temp_dir().join(format!("zap-sender-test-{}.csv", std::process::id()));
        assert_eq!(store.export_csv(&path)?, 1);
        let content = std::fs::read_to_string(&path)?;
        assert!(content.contains("\"Bruno, Jr.\""));
        std::fs::remove_file(path)?;
        Ok(())
    }
}
