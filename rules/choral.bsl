; CHORUST BSL Rule Base (after Dr. Kemal Ebcioğlu's BSL — RC 12628 & JLP 1990)
; First-order predicate logic rules evaluated live by chorust_core::bsl during search.
;
; Syntax:
;   RULE <name> <expr>                 -- hard constraint (must hold for every candidate)
;   HEURISTIC <weight> <name> <expr>   -- soft preference (adds <weight> when true)
;
; Quantifiers: (A v <expr>) forall voice v in {B,T,A,S}, (E v <expr>) exists voice v
;              (A2 v1 v2 <expr>) forall voice pairs v1 < v2
; Connectives: (not e), (and e1 e2 ...), (or e1 e2 ...), (=> a b)
; Predicates:  (crossing v1 v2), (p5_par v1 v2), (p8_par v1 v2), (lt_doubled),
;              (outer_contrary), (bass_step), (bass_third), (all_same_dir),
;              (circle_of_fifths), (fermata), (root_pos), (first_inv), (tonic_key)

RULE BSL_no_voice_crossing
  (A2 v1 v2 (not (crossing v1 v2)))

RULE BSL_no_parallel_fifths
  (A2 v1 v2 (not (p5_par v1 v2)))

RULE BSL_no_parallel_octaves
  (A2 v1 v2 (not (p8_par v1 v2)))

RULE BSL_no_doubled_leading_tone
  (not (lt_doubled))

HEURISTIC 24 BSL_outer_contrary_motion
  (outer_contrary)

HEURISTIC 22 BSL_stepwise_bass
  (bass_step)

HEURISTIC 14 BSL_bass_third_for_fillin
  (bass_third)

HEURISTIC 20 BSL_circle_of_fifths
  (circle_of_fifths)

HEURISTIC -28 BSL_avoid_all_parallel
  (all_same_dir)

HEURISTIC 15 BSL_prefer_root_at_cadence
  (=> (fermata) (root_pos))
