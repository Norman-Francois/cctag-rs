//! Distance d'Orazio robuste et vote des coupes (`orazioDistanceRobust`).

use crate::params::Params;
use crate::MarkerBank;

use super::cut::ImageCut;

/// Statistiques d'un signal : moyenne des 70 % finaux (indices `30%..100%`,
/// soit `30..100` pour `sample_cut_length = 100`), variance, puis moyennes
/// des échantillons sous/au-dessus de cette moyenne.
fn statistics(signal: &[f32]) -> Option<(f32, f32, f32)> {
    if signal.len() < 2 {
        return None;
    }
    let start = (signal.len() * 30) / 100;
    let tail = &signal[start..];
    let mean = tail.iter().sum::<f32>() / tail.len() as f32;
    let variance = tail.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / tail.len() as f32;
    if !variance.is_finite() || variance <= f32::EPSILON {
        return None;
    }
    let mut inf_sum = 0.0f32;
    let mut inf_count = 0usize;
    let mut sup_sum = 0.0f32;
    let mut sup_count = 0usize;
    let mut started = false;
    for &value in signal {
        if !started && value < mean {
            started = true;
        }
        if started {
            if value < mean {
                inf_sum += value;
                inf_count += 1;
            } else {
                sup_sum += value;
                sup_count += 1;
            }
        }
    }
    if inf_count == 0 || sup_count == 0 {
        return None;
    }
    Some((
        inf_sum / inf_count as f32,
        sup_sum / sup_count as f32,
        variance,
    ))
}

/// `dis` de `Identification.hpp` : peine quadratique asymétrique.
#[inline]
fn dis(signal: f32, digit: f32, mub: f32, muw: f32, variance: f32) -> f32 {
    let d = if digit < 0.0 {
        (signal - mub).max(0.0)
    } else {
        (signal - muw).min(0.0)
    };
    d * d / (2.0 * variance)
}

fn log_sum_exp(values: &[f64]) -> f64 {
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !max.is_finite() {
        return max;
    }
    max + values.iter().map(|v| (v - max).exp()).sum::<f64>().ln()
}

/// Vote des coupes. Renvoie `(index 0-based du gagnant, score)`.
///
/// Les probabilités relatives entre IDs d'une même coupe sont calculées par
/// log-sum-exp (soustraction du maximum de `-distance`) : le gagnant est
/// l'ID de plus forte probabilité. Le score est la moyenne des probabilités
/// absolues `exp(-distance)` des coupes ayant voté pour le gagnant, évaluée
/// en domaine logarithmique pour éviter tout sous-dépassement.
pub(crate) fn vote(
    cuts: &[ImageCut],
    bank: &MarkerBank,
    params: &Params,
    begin_sig: f32,
) -> Option<(usize, f32)> {
    if bank.is_empty() || cuts.is_empty() {
        return None;
    }
    let mut votes = vec![0usize; bank.len()];
    let mut winner_logps: Vec<Vec<f64>> = vec![Vec::new(); bank.len()];

    for cut in cuts {
        if cut.out_of_bounds || cut.signal.len() < 2 {
            continue;
        }
        let (mub, muw, variance) = match statistics(&cut.signal) {
            Some(values) => values,
            None => continue,
        };
        let n = cut.signal.len();
        let step = (cut.end_sig - cut.begin_sig) / (n - 1) as f32;
        let begin = if params.n_crowns == 4 {
            0.26
        } else {
            begin_sig
        };

        let mut logp = Vec::with_capacity(bank.len());
        for signature in bank.signatures() {
            let mut distance = 0.0f32;
            for (i, &value) in cut.signal.iter().enumerate() {
                let x = begin + i as f32 * step;
                let crossings = signature.iter().filter(|&&r| 1.0 / r <= x).count();
                let digit = if crossings % 2 == 0 { 1.0 } else { -1.0 };
                distance += dis(value, digit, mub, muw, variance);
            }
            logp.push(if distance.is_finite() {
                -(distance as f64)
            } else {
                f64::NEG_INFINITY
            });
        }

        let max_logp = logp.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if !max_logp.is_finite() {
            continue;
        }
        // Probabilités relatives : exp(logp - max) ; le gagnant est aussi
        // l'ID de distance minimale.
        let mut winner = 0usize;
        for (i, &value) in logp.iter().enumerate() {
            if value == max_logp {
                winner = i;
                break;
            }
        }
        votes[winner] += 1;
        winner_logps[winner].push(logp[winner]);
    }

    // Le C++ parcourt les IDs avec `>` : le premier ID à égalité gagne.
    let mut index = 0usize;
    for i in 1..votes.len() {
        if votes[i] > votes[index] {
            index = i;
        }
    }
    if votes[index] == 0 {
        return None;
    }
    // mean(exp(logp)) calculé comme exp(logsumexp(logp) - log(n)).
    let log_score = log_sum_exp(&winner_logps[index]) - (votes[index] as f64).ln();
    let score = if log_score.is_finite() {
        log_score.exp() as f32
    } else {
        0.0
    };
    Some((index, score))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dis_is_one_sided() {
        assert_eq!(dis(2.0, -1.0, 1.0, 3.0, 0.5), 1.0);
        assert_eq!(dis(0.0, -1.0, 1.0, 3.0, 0.5), 0.0);
        // digit +1 pénalise les signaux sous la moyenne blanche `muw`.
        assert_eq!(dis(2.0, 1.0, 1.0, 3.0, 0.5), 1.0);
        assert_eq!(dis(1.0, 1.0, 1.0, 3.0, 0.5), 4.0);
    }

    #[test]
    fn log_sum_exp_handles_large_negatives() {
        let value = log_sum_exp(&[-1000.0, -1001.0]);
        let expected = -1000.0 + (1.0 + (-1.0f64).exp()).ln();
        assert!((value - expected).abs() < 1e-9);
    }

    #[test]
    fn flat_signal_has_no_statistics() {
        let signal = vec![100.0; 100];
        assert!(statistics(&signal).is_none());
    }

    #[test]
    fn statistics_and_vote_work_for_custom_sample_cut_lengths() {
        let bank = MarkerBank::new(3).unwrap();
        let sig = bank.signature(0).unwrap();
        let begin_sig = 0.25f32;
        let end_sig = 1.0f32;

        let make_cut = |len: usize| -> ImageCut {
            let step = (end_sig - begin_sig) / (len - 1) as f32;
            let signal: Vec<f32> = (0..len)
                .map(|i| {
                    let x = begin_sig + i as f32 * step;
                    let crossings = sig.iter().filter(|&&r| 1.0 / r <= x).count();
                    if crossings % 2 == 0 {
                        200.0
                    } else {
                        20.0
                    }
                })
                .collect();
            ImageCut {
                start: crate::geom::Point2::new(0.0, 0.0),
                stop: crate::geom::Point2::new(10.0, 0.0),
                begin_sig,
                end_sig,
                signal,
                out_of_bounds: false,
                gradient: None,
            }
        };

        for len in [20usize, 64, 100] {
            let cut = make_cut(len);
            let params = Params {
                sample_cut_length: len,
                ..Params::default()
            };
            assert!(params.validate().is_ok());
            assert!(
                statistics(&cut.signal).is_some(),
                "statistics failed for len={len}"
            );
            let res = vote(&[cut], &bank, &params, begin_sig);
            assert_eq!(res.map(|(id, _)| id), Some(0), "vote failed for len={len}");
        }

        // For len = 100, start = 30 matches C++ Identification.cpp:93 exactly.
        let mut s100 = vec![10.0f32; 100];
        s100[..30].fill(500.0);
        for (i, v) in s100[30..].iter_mut().enumerate() {
            *v = if i % 2 == 0 { 20.0 } else { 40.0 };
        }
        let (_, _, var) = statistics(&s100).unwrap();
        assert!(
            (var - 100.0).abs() < 1e-4,
            "expected tail variance 100, got {var}"
        );
    }

    #[test]
    fn vote_skips_cut_when_all_logps_are_non_finite() {
        let mut signal = vec![0.0f32; 100];
        signal[0] = 0.0;
        signal[1] = 1e25;
        for (i, v) in signal.iter_mut().enumerate().skip(2) {
            *v = if i % 2 == 0 { 10.0 } else { 20.0 };
        }
        assert!(
            statistics(&signal).is_some(),
            "signal must pass statistics() so vote() reaches distance accumulation"
        );
        let cut = ImageCut {
            start: crate::geom::Point2::new(0.0, 0.0),
            stop: crate::geom::Point2::new(10.0, 0.0),
            begin_sig: 0.25,
            end_sig: 1.0,
            signal,
            out_of_bounds: false,
            gradient: None,
        };
        let bank = MarkerBank::new(3).unwrap();
        let params = Params::default();
        assert!(
            vote(&[cut], &bank, &params, 0.25).is_none(),
            "non-finite max_logp must not cast a bogus vote for ID 0"
        );
    }
}
