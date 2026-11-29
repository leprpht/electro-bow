# Stage 10 causal monophonic pitch candidate

## Signal and clock

One prepared lane accepts the guitar DI sample before Attack. For finite x clamp to ±16 FS. Substitute zero for a nonfinite sample and withhold pitch until its finite FIR/difference support expires. Apply y=c(y₋₁+x−x₋₁), c=exp(−2π30/fs). Update fast energy E←E+α(y²−E) with α=1−exp(−1/(.004fs)). Fast level is √max(0,E). Each transport reset clears the HP, FIR, level and analysis state and establishes the caller's generation and host origin.

Reuse the prepared A1 normalized Blackman FIR of length 32D+1, center 16D and cutoff .34F. D=floor(fs/8000), F=fs/D, W=ceil(F/65), K=W+1 and H=round(.005F). The supported host range is 32–192 kHz. With zero-based generation age, emit z at D−1 modulo D and decide at HD−1 modulo HD after W+K real emissions. Earlier hops carry an invalid frame. Each lane has its own clock. A zero-length partition consumes zero ticks. The interval from max(origin,end−D(W+K−1+32)) through end owns the finite FIR and difference aperture. The HP and RMS retain recursive history from the current generation. [A1 and A2](ELECTROBOW_TARGET_ARCHITECTURE.md)

## Source-band support in the 1.7.0 candidate

At a valid hop ending on inclusive host tick t let J=HD and n be the newest decimated index. Calculate B=Σ z[n−j]²/H for j=0…H−1 and S=Σ y[t−16D−j]²/J for j=0…J−1. B and S are mean-square FS². Each decimated emission corresponds to the D host samples ending on its delayed source center. Admit fractional scoring when B≥max(1e−10 FS²,1e−6 S). The .00001 FS RMS absolute floor is below the A3 keep threshold. The relative floor rejects residual periodicity more than 60 dB down in energy. Calibration uses the retained lowest-level eligible and weak-fundamental cases together with paired interfering-tone controls.

Accumulate S chronologically from the existing host ring and clear its accumulator after each due hop. Read B from the final H A1 emissions. Prehistory is zero. Transport reset clears both histories, the partial source sum, the completed power and clean-input count. Finite bounded input bounds each sum. The existing Warming and InvalidSource decisions take precedence. Insufficient band support emits UnsupportedBand and the ordinary withheld-frame values. [Calibration and replay](../implementation/status/STAGE_10_1_A2_CLOSURE.md)

## Period construction and ranking

For k=1…K define d[k]=Σᵢ(z[n−i]−z[n−i−k])² with i=0…W−1. At each emission add the newest pair square and subtract the expired one. At each hop recompute one lag directly, cycling 1…K, starting at 1. Set c[0]=1, s[k]=Σⱼ₌₁ᵏ max(0,d[j]), and c[k]=k max(0,d[k])/s[k] for s[k]>1e−12, else 1. YIN motivates evaluating troughs before choosing among multiples. The signed-off failures require an independent test of fractional repetition. [De Cheveigné and Kawahara, §§II.C–F](https://www.ee.columbia.edu/~dpwe/e6820/papers/deChevK02-yin.pdf) · [Frozen experiment](../implementation/status/SPECIFICATION_SIGNOFF.md)

1. Scan t=2…K−1 where c[t]≤c[t−1] and c[t]<c[t+1]. The three-point quadratic for values a,b,c uses curvature C=a−2b+c, slope B=(c−a)/2 and offset u=clip(−B/C,−.5,.5) if C>1e−12, else zero. Its ordinate is b+u(B+Cu/2). Clamp the CMND ordinate to [0,1]. Above lag 12 discard coarse depths >.26. At short periods the coarse ordinate can overstate the true depth even when a waveform repeats almost exactly.
2. For τ=t+j/4, j=−3…3, compare xᵢ=z[n−i] to yᵢ=z[n−i−τ] at ages i=8…W−9. Integer reads are exact. For the fractional part q, interpolate along increasing sample age with taps m=−7…8 proportional to sinc(m−q)·(.42+.5 cos(π(m−q)/8)+.08 cos(π(m−q)/4)), normalized to unit sum. The integrated selector computes the three fractional histories from the shared integer-age ring at the decision hop. Every contributing sample is available at the current hop.
3. Compute e(τ)=Σ(xᵢ−yᵢ)²/max(1e−12,Σ(xᵢ²+yᵢ²)). Choose the lowest grid value, earliest on ties. Refine interior minima with the same quadratic and clamped offset in quarter-grid units. At an outer minimum use that point. Set e=max(0,refined ordinate), T=t+(j+u)/4 and f=F/T.
4. If f>1320·1.005 and e≤.001, withhold the frame. Otherwise discard out-of-range candidates individually and continue. The measurement interval is [65·.995,1320·1.005], with physical Hz clamped to [65,1320]. When e≤.001 use e as depth. Otherwise use max(coarse depth,e). Retain depths ≤.26.
5. Keep the shortest candidate until a later one reduces e by more than .001. Stop at e≤.001. Half-period shifts leave a difference from odd harmonics. A real weak fundamental can therefore favor the full period. Equally good repetitions at longer multiples retain the earlier lag.

## Ambiguity and controller evidence

Test for energy at the winning frequency. With T=F/f, M=floor(2W/T), A=MT and hᵢ=(1−cos(2πi/A))/2 for i=0…floor(A), compute

```text
P = 2 |Σ hᵢ z[n−i] exp(j·2π·f·i/F)|² / max(1e−24, (Σ hᵢ)(Σ hᵢ z[n−i]²))
```

Require P≥.0003 and e≤.075. For e>.025 also require P≥.08. The integer-period aperture suppresses leakage from louder neighboring harmonics. This final veto withholds evidence when a common period lacks identifiable fundamental energy. For the accepted frequency Q=1−depth. Initiating evidence requires depth<.15 and Q≥.85. Follow evidence requires Q≥.74. Withheld frames carry no Hz, Q=0 and both decisions false.

| Field | Stage 11 interpretation |
|---|---|
| generation, first, end | Generation and inclusive host-clock support. Consume only matching generation and lane. |
| valid, rejection | Valid describes source history. Warming and InvalidSource distinguish incomplete and contaminated support. NoPeriod, OutsideRange and Ambiguous describe a valid window with withheld evidence. |
| hz, quality | Some(Hz) indicates a voiced periodic observation. Zero quality accompanies None. |
| fast, start, follow | Combine the respective periodicity bit with the controller's current level threshold and opening/continuity conditions. The fixed study gates use .001 FS, .004 for recorded discovery, and zero for the unpitched stress. |

A3 owns slow RMS, onset/brightness evidence from A1, two-frame 65-cent confirmation, discontinuous changes above 150 cents, repick, hold, release and live typed receipts. Stage 10 uses continuous Hz without a pitch prior or octave folding. No source serial is allocated by A2. The first valid estimate, confirmed pair and eventual wet onset have separate timestamps. The direct path can continue throughout acquisition or ambiguity.

## Bounded work and interpretation

The prepared stream shares one HP ring, A1 kernel, integer-age ring and lag arrays with I1 capture. Each A1 emission advances the rolling differences. A supported hop reconstructs at most three 16-tap interpolations per stored age using temporary binary64 arrays. Stereo processes the lanes sequentially. Hop work adds one W-pair rebase, K normalizations, up to K−2 trough checks with seven W−16 pair comparisons each and at most 2W+1 projection samples. Both complex rotations use local scalar state. No new audio buffering or compensable plugin latency is introduced.

The finite window cannot distinguish all double stops, close beating tones or an in-range periodic interferer. An even-only spectrum can identify the audible upper pitch. A missing fundamental can yield withheld evidence. In particular 110+120 Hz is exactly representable as a 115 Hz sinusoid with signed 5 Hz amplitude modulation. Measured coverage and its implications for controller confirmation are in the handoff. Independent Review 10 owns these proposed evidence rules and their applicability to Stage 11. [Implementation measurements](../implementation/status/STAGE_10_FINAL_A2_IMPLEMENTATION.md)
