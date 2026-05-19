use super::{models::*, Pool};
use crate::error::{ApiResult, AppError};
use chrono::Utc;
use sqlx::Row;
use uuid::Uuid;

// Account Queries
pub async fn create_account(pool: &Pool, req: &CreateAccountRequest) -> ApiResult<Account> {
    let uuid = Uuid::new_v4().to_string();
    let expired = Utc::now()
        .checked_add_signed(chrono::Duration::days(req.days))
        .unwrap()
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let quota_bytes = ((req.quota_gb.unwrap_or(0.0)) * 1_073_741_824.0) as i64;
    let max_ip = req.max_ip.unwrap_or(2);
    let hashed = bcrypt::hash(&req.password, bcrypt::DEFAULT_COST)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("bcrypt: {e}")))?;

    let acc = sqlx::query_as::<_, Account>(
        r#"INSERT INTO accounts(uuid, username, password, protocol, transport, quota_bytes, max_ip, expired_at, note)
           VALUES(?,?,?,?,?,?,?,?,?)
           RETURNING *"#,
    )
    .bind(&uuid)
    .bind(&req.username)
    .bind(&hashed)
    .bind(&req.protocol)
    .bind(&req.transport)
    .bind(quota_bytes)
    .bind(max_ip)
    .bind(&expired)
    .bind(&req.note)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            AppError::Conflict(format!("Username '{}' already exists", req.username))
        } else {
            AppError::Database(e)
        }
    })?;

    Ok(acc)
}

pub async fn get_account_by_username(pool: &Pool, username: &str) -> ApiResult<Account> {
    sqlx::query_as::<_, Account>("SELECT * FROM accounts WHERE username = ?")
        .bind(username)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Account '{}' not found", username)))
}

pub async fn get_account_by_id(pool: &Pool, id: i64) -> ApiResult<Account> {
    sqlx::query_as::<_, Account>("SELECT * FROM accounts WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Account id={} not found", id)))
}

pub async fn list_accounts(pool: &Pool, q: &PaginationQuery) -> ApiResult<(Vec<Account>, i64)> {
    let page = q.page.unwrap_or(1).max(1);
    let limit = q.limit.unwrap_or(50).min(500) as i64;
    let offset = ((page - 1) as i64) * limit;

    let search = q.search.as_deref().unwrap_or("");
    let protocol_filter = q.protocol.as_deref().unwrap_or("");
    let status_filter = q.status.as_deref().unwrap_or("");

    let rows = sqlx::query_as::<_, Account>(
        r#"SELECT * FROM accounts
           WHERE (? = '' OR username LIKE '%' || ? || '%')
             AND (? = '' OR protocol = ?)
             AND (? = '' OR status = ?)
           ORDER BY id DESC LIMIT ? OFFSET ?"#,
    )
    .bind(search)
    .bind(search)
    .bind(protocol_filter)
    .bind(protocol_filter)
    .bind(status_filter)
    .bind(status_filter)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let total: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*) FROM accounts
           WHERE (? = '' OR username LIKE '%' || ? || '%')
             AND (? = '' OR protocol = ?)
             AND (? = '' OR status = ?)"#,
    )
    .bind(search)
    .bind(search)
    .bind(protocol_filter)
    .bind(protocol_filter)
    .bind(status_filter)
    .bind(status_filter)
    .fetch_one(pool)
    .await?;

    Ok((rows, total))
}

pub async fn update_account_status(pool: &Pool, id: i64, status: &str) -> ApiResult<()> {
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    sqlx::query("UPDATE accounts SET status=?, updated_at=? WHERE id=?")
        .bind(status)
        .bind(now)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_account(
    pool: &Pool,
    id: i64,
    req: &UpdateAccountRequest,
) -> ApiResult<Account> {
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

    if let Some(pwd) = &req.password {
        let hashed = bcrypt::hash(pwd, bcrypt::DEFAULT_COST)
            .map_err(|e| AppError::Internal(anyhow::anyhow!("bcrypt: {e}")))?;
        sqlx::query("UPDATE accounts SET password=?, updated_at=? WHERE id=?")
            .bind(hashed)
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
    }

    if let Some(status) = &req.status {
        sqlx::query("UPDATE accounts SET status=?, updated_at=? WHERE id=?")
            .bind(status)
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
    }

    if let Some(quota_gb) = req.quota_gb {
        let quota_bytes = (quota_gb * 1_073_741_824.0) as i64;
        sqlx::query("UPDATE accounts SET quota_bytes=?, updated_at=? WHERE id=?")
            .bind(quota_bytes)
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
    }

    if let Some(max_ip) = req.max_ip {
        sqlx::query("UPDATE accounts SET max_ip=?, updated_at=? WHERE id=?")
            .bind(max_ip)
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
    }

    if let Some(note) = &req.note {
        sqlx::query("UPDATE accounts SET note=?, updated_at=? WHERE id=?")
            .bind(note)
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
    }

    get_account_by_id(pool, id).await
}

pub async fn extend_account(pool: &Pool, id: i64, days: i64) -> ApiResult<Account> {
    let acc = get_account_by_id(pool, id).await?;
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let base = if acc.status == "expired" {
        Utc::now()
    } else {
        chrono::DateTime::parse_from_str(&acc.expired_at, "%Y-%m-%d %H:%M:%S")
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now())
    };

    let new_expiry = base
        .checked_add_signed(chrono::Duration::days(days))
        .unwrap()
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();

    sqlx::query("UPDATE accounts SET expired_at=?, status='active', updated_at=? WHERE id=?")
        .bind(new_expiry)
        .bind(now)
        .bind(id)
        .execute(pool)
        .await?;

    get_account_by_id(pool, id).await
}

pub async fn delete_account(pool: &Pool, id: i64) -> ApiResult<()> {
    sqlx::query("DELETE FROM accounts WHERE id=?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn reset_quota(pool: &Pool, id: i64) -> ApiResult<()> {
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    sqlx::query("UPDATE accounts SET used_bytes=0, status='active', updated_at=? WHERE id=?")
        .bind(now)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn add_used_bytes(pool: &Pool, id: i64, bytes: i64) -> ApiResult<()> {
    sqlx::query("UPDATE accounts SET used_bytes = used_bytes + ? WHERE id=?")
        .bind(bytes)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_expired_accounts(pool: &Pool) -> ApiResult<Vec<Account>> {
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let rows = sqlx::query_as::<_, Account>(
        "SELECT * FROM accounts WHERE status='active' AND expired_at < ?",
    )
    .bind(now)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn get_quota_exceeded_accounts(pool: &Pool) -> ApiResult<Vec<Account>> {
    let rows = sqlx::query_as::<_, Account>(
        "SELECT * FROM accounts WHERE status='active' AND quota_bytes > 0 AND used_bytes >= quota_bytes",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn get_server_stats(pool: &Pool) -> ApiResult<ServerStats> {
    let today = Utc::now().format("%Y-%m-%d").to_string();

    let total_accounts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts")
        .fetch_one(pool)
        .await?;
    let active_accounts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE status='active'")
            .fetch_one(pool)
            .await?;
    let expired_accounts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE status='expired'")
            .fetch_one(pool)
            .await?;
    let locked_accounts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE status='locked'")
            .fetch_one(pool)
            .await?;
    let active_sessions: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE is_active=1")
            .fetch_one(pool)
            .await?;
    let total_rx_today: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(rx_bytes), 0) FROM bandwidth_log WHERE log_date=?")
            .bind(&today)
            .fetch_one(pool)
            .await?;
    let total_tx_today: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(tx_bytes), 0) FROM bandwidth_log WHERE log_date=?")
            .bind(&today)
            .fetch_one(pool)
            .await?;

    Ok(ServerStats {
        total_accounts,
        active_accounts,
        expired_accounts,
        locked_accounts,
        active_sessions,
        total_rx_today,
        total_tx_today,
    })
}

// Session Queries
pub async fn create_session(
    pool: &Pool,
    account_id: i64,
    session_id: &str,
    protocol: &str,
    transport: Option<&str>,
    ip: &str,
    device_id: Option<&str>,
) -> ApiResult<()> {
    sqlx::query(
        r#"INSERT INTO sessions(account_id, session_id, protocol, transport, ip_address, device_id)
           VALUES(?,?,?,?,?,?)"#,
    )
    .bind(account_id)
    .bind(session_id)
    .bind(protocol)
    .bind(transport)
    .bind(ip)
    .bind(device_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn close_session(pool: &Pool, session_id: &str, rx: i64, tx: i64) -> ApiResult<()> {
    sqlx::query("UPDATE sessions SET is_active=0, rx_bytes=rx_bytes+?, tx_bytes=tx_bytes+?, last_seen=datetime('now') WHERE session_id=?")
        .bind(rx)
        .bind(tx)
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_session_bandwidth(
    pool: &Pool,
    session_id: &str,
    rx: i64,
    tx: i64,
) -> ApiResult<()> {
    sqlx::query("UPDATE sessions SET rx_bytes=rx_bytes+?, tx_bytes=tx_bytes+?, last_seen=datetime('now') WHERE session_id=?")
        .bind(rx)
        .bind(tx)
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_active_sessions_for_account(
    pool: &Pool,
    account_id: i64,
) -> ApiResult<Vec<Session>> {
    let rows =
        sqlx::query_as::<_, Session>("SELECT * FROM sessions WHERE account_id=? AND is_active=1")
            .bind(account_id)
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

pub async fn kill_all_sessions_for_account(pool: &Pool, account_id: i64) -> ApiResult<i64> {
    let result = sqlx::query("UPDATE sessions SET is_active=0 WHERE account_id=? AND is_active=1")
        .bind(account_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() as i64)
}

pub async fn count_active_ips(pool: &Pool, account_id: i64) -> ApiResult<i64> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT ip_address) FROM sessions WHERE account_id=? AND is_active=1",
    )
    .bind(account_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

// Bandwidth rollup
pub async fn flush_bandwidth(pool: &Pool, account_id: i64, rx: i64, tx: i64) -> ApiResult<()> {
    let today = Utc::now().format("%Y-%m-%d").to_string();
    sqlx::query(
        r#"INSERT INTO bandwidth_log(account_id, log_date, rx_bytes, tx_bytes) VALUES(?,?,?,?)
           ON CONFLICT(account_id, log_date) DO UPDATE SET rx_bytes=rx_bytes+excluded.rx_bytes, tx_bytes=tx_bytes+excluded.tx_bytes"#,
    )
    .bind(account_id)
    .bind(today)
    .bind(rx)
    .bind(tx)
    .execute(pool)
    .await?;
    Ok(())
}

// Webhooks
pub async fn get_active_webhooks(pool: &Pool) -> ApiResult<Vec<Webhook>> {
    let rows = sqlx::query_as::<_, Webhook>("SELECT * FROM webhooks WHERE is_active=1")
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

// Auth
pub async fn validate_api_token(pool: &Pool, token: &str) -> ApiResult<ApiToken> {
    let hash = crate::utils::crypto::sha256_hex(token);
    let tok = sqlx::query_as::<_, ApiToken>(
        "SELECT * FROM api_tokens WHERE token_hash=? AND is_active=1",
    )
    .bind(hash)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::Unauthorized)?;

    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let _ = sqlx::query("UPDATE api_tokens SET last_used=? WHERE id=?")
        .bind(now)
        .bind(tok.id)
        .execute(pool)
        .await;

    Ok(tok)
}

pub async fn list_bandwidth_history(
    pool: &Pool,
    account_id: i64,
    days: i64,
) -> ApiResult<Vec<BandwidthLog>> {
    let rows = sqlx::query_as::<_, BandwidthLog>(
        "SELECT * FROM bandwidth_log WHERE account_id=? ORDER BY log_date DESC LIMIT ?",
    )
    .bind(account_id)
    .bind(days)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn all_active_sessions(pool: &Pool) -> ApiResult<Vec<Session>> {
    let rows = sqlx::query_as::<_, Session>(
        "SELECT * FROM sessions WHERE is_active=1 ORDER BY connected_at DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}
