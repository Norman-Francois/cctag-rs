//! Gestion configurable du pool de threads Rayon (ADR-0036).

/// Exécute `f` dans le pool Rayon configuré par `num_threads` :
/// - `Some(1)` : exécution séquentielle directe sur le thread appelant ;
/// - `None` : utilise le pool global Rayon (tous les cœurs disponibles) ;
/// - `Some(n)` (`n >= 2`) : construit un pool dédié de `n` threads.
///
/// Lorsque la feature `parallel` est désactivée, `f` s'exécute directement.
pub(crate) fn run_with_threads<R: Send>(
    num_threads: Option<usize>,
    f: impl FnOnce() -> R + Send,
) -> R {
    #[cfg(feature = "parallel")]
    {
        match num_threads {
            Some(1) | None => f(),
            Some(n) => {
                // Évite de recréer un pool imbriqué si l'appel vient déjà d'un worker Rayon.
                if rayon::current_thread_index().is_some() {
                    return f();
                }
                if let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(n).build() {
                    pool.install(f)
                } else {
                    f()
                }
            }
        }
    }
    #[cfg(not(feature = "parallel"))]
    {
        let _ = num_threads;
        f()
    }
}
