# On-device AI: audio -> light show

## Is it feasible on the ESP32-P4?

Yes, if the model does the right job. The P4 has two 400 MHz RISC-V cores with
an FPU and SIMD "AI" extensions; Espressif runs small vision CNNs on it at
several FPS. An audio model that reads 16–64 spectral features about 60 times
per second and has ~50–200k parameters needs single-digit millions of MACs per
second, a few percent of one core even in plain scalar Rust.

What isn't realistic: a model that **generates laser geometry** in real time.
That's large, hard to train, and unsafe to trust.

## Design: the model outputs *control signals*, not points

```text
mic (I2S, 16 kHz) ─► FeatureExtractor ─► ControlModel ─► ShowControl ─► show engine
                     (RMS, bands, flux)   (heuristic now,   energy, bass/mid/treble,
                                           tiny NN later)    onset, beat phase, BPM,
                                                             section-change probability
```

- `ShowControl` drives preset modulation (`ModSource::Audio { feature }` in
  `show-model`) and cue changes. One `section_change` spike can move to the
  next preset in a playlist, onsets trigger strobes and hits, and beat phase
  syncs rotation.
- The output space is small and bounded, so a bad prediction only looks a bit
  off musically. It can't produce dangerous output, and everything still
  passes the safety stage.

## Phases

1. **Heuristic baseline** (in `audio-ai` now): envelope follower and adaptive
   onset threshold. Ships first and gives a reference to beat.
2. **Spectral features**: 512-point FFT (`microfft`) -> 8–32 log-mel bands;
   tempo via autocorrelation of onset strength; beat phase from a PLL.
3. **Learned model**: a small 1D-conv or GRU over a ~1 s feature window
   predicting onset / beat / downbeat / section change (and optionally "mood"
   to pick a palette).
   - **Training in Rust** with [`burn`](https://burn.dev) on a desktop GPU,
     in `tools/model-train` (to add).
   - **Inference on device**: export weights to a flat int8/f32 blob and use
     hand-written kernels in `audio-ai`, or `burn`'s `no_std` ndarray
     backend. Start with f32; quantise if profiling says so.
   - **Data**: tracks with beat/downbeat annotations (public MIR datasets) plus
     your own sets labelled in the web suite ("mark section changes while
     listening").

## Latency budget (target < 60 ms mic-to-photon)

| Stage | Budget |
|---|---|
| I2S DMA + hop | 16 ms |
| Features + model | < 2 ms |
| Render (next frame) | ≤ 16 ms |
| DAC buffer | ~30 ms |

A configurable *visual offset* shifts beat-phase predictions forward to cancel
the pipeline delay. That works because beats are predictable, even though
onsets aren't.
