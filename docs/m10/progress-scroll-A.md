# Scroll A (single producer) progress
Before (offscreen Ticker, stress --run threads, 2 runs):
- 60Hz: moves p50 0.02-0.03 p99 2.48-6.96 max 2.89-10.30; click-after-wheel p50 5.26-6.33 p99 21.40-27.28
- 120Hz: moves p50 0.02 p99 2.29-3.88 max 7.59-9.36; click-after-wheel p50 0.67-0.99 p99 11.13-13.60
After (same harness + render hop), 2 runs:
- 60Hz drawing: moves p99 3.54-5.08; click-after-wheel p50 0.03 p99 7.62-10.89; hop p99 0.16-0.19 max 0.38
- 120Hz drawing: moves p99 2.51-5.22; click p50 0.04-0.68 p99 8.88-10.84; hop p99 0.40-0.42 max 0.46
- idle: hop p99 0.02-0.03 max <=0.09
ADR-0033 written; 0032 + index updated. All done; interact span test failing = clip agent's area.
