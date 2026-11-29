# Stage 10.1 · A2 source support and public receipt checks

Entry was clean on `feature/bowed-string-engine` at Review 10, `6d31386fec84d5d1099bfec9b9330239a8487e35`. The correction and shared-analysis revision is `63d22aff58036cdeb7804e5504de68390424b6f1`. The owner's assignment authorizes local live integration and one comprehensive independent review. Independent disposition remains open.

## R10-1

On the entry executable the 48 kHz, 7,560 Hz sine at phase .37 and peak .03/.35 FS gave start and follow on 30/30 hops at both levels between 100 and 250 ms. The first estimated frequencies were 439.9981 and 439.9976 Hz. The source amplitude envelope had passed the level gate even though the decimated signal contained only FIR leakage.

The new predicate compares mean-square analysis-band and source energy on the last completed hop, centered on the same source interval through the FIR group delay. The absolute floor is 1e−10 FS² and the relative floor is one millionth of the source mean square. Both apply before fractional repetition scoring. A failed check emits UnsupportedBand, absent Hz, zero quality and two clear bits. The independent reference takes direct sums from its chronological conditioned and decimated arrays. [Signal law and clock](../../architecture/ELECTROBOW_A2_FINAL_PITCH_SPECIFICATION.md)

The validator tests 36 input configurations. Each combination of rate and interfering tone has two interfering amplitudes, each with a stop-band-only case, a .003 FS peak in-band control and a mixture. It checks every scored frame. The reproduced tones include 7,560 Hz at 32/48/192 kHz, 8,135 Hz at 34.3 kHz, 9,559.75 Hz at 39,999 Hz and 8,110 Hz at 48 kHz. The genuine components at 440 or 110 Hz retain both bits. [Permanent witnesses](../../../tools/validation-rs/src/pitch/final_a2/diagnostics.rs)

The frozen 6,725 fixtures gave 175,924 direct-oracle comparisons and 13,450 scored rows. Start and follow each retained all 120,421 eligible labeled stationary, harmonic, onset and regression observations with zero gross errors. The scored rows are byte-identical to the reviewed run, including median and p95 worst cases of .188 and 1.708 cents. Direct maximum errors in difference, normalized difference, Hz and quality were 5.33e−13 FS², 1.475e−6, 2.28e−13 Hz and 8.28e−12. The archived integer/fitted/deepest selector failures keep their original disposition. [Stage 10.1 receipt](../../../build/stage-10-1/qualification/pitch-final/run-qQ8oRZ/receipt.json) · [Historical comparisons](REVIEW_10_FINAL_A2_IMPLEMENTATION.md)

## R10-2

The public grader derives D, analysis rate, W, K, H, scored interval and number of available slots from each registered case. First time must round-trip exactly from an eligible host-lattice tick. A frozen digest binds the labeled first observations. The DI reader independently joins each first accepted tick and count to the trace. Empty and populated observations have distinct frequency and time requirements.

The grader requires four rate rows, the exact hop, sample counts for all four callback classes, ordinary timing, allocation observations, ordered B=1/16/64/127 maxima, and the platform's worker stack observation. Public inspection accepted the unchanged positive run. Copies of it with coherent artifact digests and matching terminal/current receipts failed at the registered pitch lattice and resource predicates respectively. [Permanent public negative controls](../../../tools/validation-rs/tests/publication.rs) · [Control run](../../../build/stage-10-1/controls.log)

The final shipping revision repeated the independent qualification and both rehashed receipt checks. The frozen rows SHA-256 was identical to Review 10, `73c9a12e66ad47e383ee2a0843ef8971d73465dc04dde94854a931f51f5aa596`. [Final A2 receipt](../../../build/1.7.0/candidate/pitch-final/run-mNbdGy/receipt.json) · [Final controls](../../../build/1.7.0/candidate-negatives.log)

Both focused local checks passed. Review 10's measurements and counterexamples remain available. Shared ownership and delivered musical behavior are measured separately. [Integrated engine](STAGE_11_12_INTEGRATED_ENGINE.md)
