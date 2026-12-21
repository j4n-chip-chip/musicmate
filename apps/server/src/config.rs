//! Server settings, read only from environment variables (secrets never live in code).

use std::net::SocketAddr;

/// What is wrong with the settings.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ConfigError {
    /// A required variable is not set.
    #[error("missing setting {0}: set this environment variable (see apps/server/.env.example)")]
    Missing(&'static str),
    /// A variable is set but cannot be used.
    #[error("bad setting {0}: {1}")]
    Bad(&'static str, String),
}

/// Everything the server needs to start.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// PostgreSQL connection, `DATABASE_URL`.
    pub database_url: String,
    /// Where uploads go, `STORAGE_URL`: `s3://bucket` (S3 keys from the
    /// usual `AWS_*` variables) or `file:///folder` for local testing.
    pub storage_url: String,
    /// Address to listen on, `BIND_ADDR` (default `0.0.0.0:8080`).
    pub bind: SocketAddr,
    /// Requests per minute from one address, `RATE_LIMIT_PER_MINUTE` (default 60).
    pub rate_per_minute: u32,
}

impl Config {
    /// Read the settings with `get` (the environment in `main`).
    ///
    /// ```
    /// use musicmate_server::config::{Config, ConfigError};
    /// let err = Config::from_vars(|_| None).unwrap_err();
    /// assert_eq!(err, ConfigError::Missing("DATABASE_URL"));
    /// ```
    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let need = |name: &'static str| {
            get(name)
                .filter(|v| !v.trim().is_empty())
                .ok_or(ConfigError::Missing(name))
        };
        let database_url = need("DATABASE_URL")?;
        let storage_url = need("STORAGE_URL")?;
        if !(storage_url.starts_with("s3://") || storage_url.starts_with("file://")) {
            return Err(ConfigError::Bad(
                "STORAGE_URL",
                "must start with s3:// or file://".into(),
            ));
        }
        let bind = get("BIND_ADDR")
            .unwrap_or_else(|| "0.0.0.0:8080".into())
            .parse()
            .map_err(|e| ConfigError::Bad("BIND_ADDR", format!("{e}")))?;
        let rate_per_minute = match get("RATE_LIMIT_PER_MINUTE") {
            None => 60,
            Some(v) => v.parse().ok().filter(|n| *n > 0).ok_or_else(|| {
                ConfigError::Bad(
                    "RATE_LIMIT_PER_MINUTE",
                    "must be a whole number above 0".into(),
                )
            })?,
        };
        Ok(Config {
            database_url,
            storage_url,
            bind,
            rate_per_minute,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn good_settings_and_defaults() {
        let c = Config::from_vars(vars(&[
            ("DATABASE_URL", "postgres://x"),
            ("STORAGE_URL", "s3://b"),
        ]));
        let c = c.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c.bind.port(), c.rate_per_minute), (8080, 60));
    }

    #[test]
    fn each_problem_names_its_setting() {
        let db = ("DATABASE_URL", "postgres://x");
        assert_eq!(
            Config::from_vars(vars(&[db])),
            Err(ConfigError::Missing("STORAGE_URL"))
        );
        let bad = |extra: (&'static str, &'static str)| match Config::from_vars(vars(&[
            db,
            ("STORAGE_URL", "file:///tmp/x"),
            extra,
        ])) {
            Err(ConfigError::Bad(name, _)) => name,
            other => panic!("{other:?}"),
        };
        assert_eq!(bad(("BIND_ADDR", "nowhere")), "BIND_ADDR");
        assert_eq!(bad(("RATE_LIMIT_PER_MINUTE", "0")), "RATE_LIMIT_PER_MINUTE");
        assert_eq!(
            Config::from_vars(vars(&[db, ("STORAGE_URL", "ftp://x")])).map(|_| ()),
            Err(ConfigError::Bad(
                "STORAGE_URL",
                "must start with s3:// or file://".into()
            ))
        );
    }
}
