//! Erreurs typées du core (ADR-0009).

use thiserror::Error;

/// Erreurs publiques renvoyées par le pipeline de détection.
#[derive(Debug, Error)]
pub enum CctagError {
    #[error("image invalide : {0}")]
    InvalidImage(String),

    #[error("banque de marqueurs : {0}")]
    Bank(String),

    #[error("ajustement d'ellipse : {0}")]
    EllipseFitting(String),

    #[error("identification : {0}")]
    Identification(String),

    #[error("entrée/sortie : {0}")]
    Io(#[from] std::io::Error),

    #[error("configuration : {0}")]
    Config(String),
}

/// Résultat utilisé dans tout le crate.
pub type Result<T> = std::result::Result<T, CctagError>;
