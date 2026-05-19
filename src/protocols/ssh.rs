/// SSH user management (system users via PAM)
use anyhow::Result;
use tokio::process::Command;
use tracing::{info, warn};

pub async fn create_user(username: &str, password: &str, expire_days: i64) -> Result<()> {
    let expire_date = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::days(expire_days))
        .unwrap()
        .format("%Y-%m-%d")
        .to_string();

    // useradd
    let status = Command::new("useradd")
        .args([
            "-e", &expire_date,
            "-s", "/bin/false",
            "-M",
            username,
        ])
        .status()
        .await?;

    if !status.success() {
        anyhow::bail!("useradd failed for {}", username);
    }

    // Set password via chpasswd
    let input = format!("{}:{}", username, password);
    let mut child = Command::new("chpasswd")
        .stdin(std::process::Stdio::piped())
        .spawn()?;

    if let Some(stdin) = child.stdin.take() {
        use tokio::io::AsyncWriteExt;
        let mut stdin = stdin;
        stdin.write_all(input.as_bytes()).await?;
    }

    child.wait().await?;
    info!("SSH user created: {}", username);
    Ok(())
}

pub async fn delete_user(username: &str) -> Result<()> {
    let status = Command::new("userdel")
        .args(["-r", username])
        .status()
        .await?;

    if !status.success() {
        warn!("userdel failed for {}", username);
    }

    info!("SSH user deleted: {}", username);
    Ok(())
}

pub async fn set_user_expiry(username: &str, expire_date: &str) -> Result<()> {
    Command::new("chage")
        .args(["-E", expire_date, username])
        .status()
        .await?;
    Ok(())
}

pub async fn lock_user(username: &str) -> Result<()> {
    Command::new("passwd")
        .args(["-l", username])
        .status()
        .await?;
    Ok(())
}

pub async fn unlock_user(username: &str) -> Result<()> {
    Command::new("passwd")
        .args(["-u", username])
        .status()
        .await?;
    Ok(())
}

pub async fn list_logged_in(username: &str) -> Result<Vec<String>> {
    let output = Command::new("who")
        .output()
        .await?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let ips: Vec<String> = stdout
        .lines()
        .filter(|line| line.starts_with(username))
        .map(|line| {
            line.split_whitespace()
                .nth(4)
                .unwrap_or("")
                .trim_matches(|c| c == '(' || c == ')')
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect();

    Ok(ips)
}

pub async fn kill_user_sessions(username: &str) -> Result<()> {
    Command::new("pkill")
        .args(["-u", username, "-KILL"])
        .status()
        .await
        .ok();
    Ok(())
}
