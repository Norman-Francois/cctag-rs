//! Erreurs typées du core ([`CctagError`]) sans exceptions ni codes magiques (ADR-0009).

use thiserror::Error;

/// Erreurs publiques renvoyées par le pipeline de détection et la banque de marqueurs.
#[non_exhaustive]
#[derive(Debug, Error)]
pub enum CctagError {
    /// Image vide, dimensions incompatibles avec Canny (`< 3×3`) ou décodage impossible.
    #[error("image invalide : {0}")]
    InvalidImage(String),

    /// Banque vide, format invalide ou signature introuvable lors d'un appel explicite.
    #[error("banque de marqueurs : {0}")]
    Bank(String),

    /// Points insuffisants (`< 5`), colinéaires ou conique dégénérée lors d'un ajustement d'ellipse.
    #[error("ajustement d'ellipse : {0}")]
    EllipseFitting(String),

    /// Échec lors de l'extraction des coupes, du raffinement d'homographie ou du vote Orazio.
    #[error("identification : {0}")]
    Identification(String),

    /// Erreur d'entrée/sortie lors de la lecture d'une banque ou d'un fichier.
    #[error("entrée/sortie : {0}")]
    Io(#[from] std::io::Error),

    /// Paramètre incohérent détecté par [`Params::validate`](crate::Params::validate).
    #[error("configuration : {0}")]
    Config(String),
}

/// Alias `Result<T, CctagError>` utilisé dans toute la bibliothèque.
pub type Result<T> = std::result::Result<T, CctagError>;

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync_static<T: Send + Sync + 'static>() {}

    #[test]
    fn cctag_error_is_send_sync_static() {
        assert_send_sync_static::<CctagError>();
    }
}
