# chatcn coders and verifier (D252)

Coders write code only, in parallel, one category each; the chatcn goal agent (d0ca931) is the one verifier.
Brief: [chatcn-code-only-brief.md](chatcn-code-only-brief.md). The supervisor session assigns the next batch when a
coder reports CODED. Two coders never share a category directory: a category's second batch (B31 after B30, B33
after B32, ...) starts only after its first is CODED.

| Batch | Category | Coder (paseo) | Status |
|---|---|---|---|
| B23 | safety | verifier (old flow) | committed 35b86c3d |
| B24 | commerce | verifier (old flow) | verifying |
| B25 | collaboration | bbb3e0d | CODED 21:54, to verify |
| B39 | frames | bbb3e0d (reused) | CODED 22:23, to verify |
| B40 | frames | bbb3e0d (reused) | CODED 22:54, to verify (coder self-checking B39+B40) |
| B26 | settings | 0e082a6 | CODED 21:45, to verify |
| B27 | shell | 34e6b9f | CODED 21:49, to verify |
| B37 | image_studio | 34e6b9f (reused) | CODED 22:23, to verify |
| B38 | image_studio | 34e6b9f (reused) | CODED 22:55, to verify (coder self-checking B37+B38) |
| B28 | billing | f481175 | CODED 22:45, to verify |
| B33 | voice | f481175 (reused) | CODED 23:12, to verify (coder self-checking B28, B33) |
| B29 | marketing | c32b7ee | CODED 21:56, to verify |
| B45 | adapters | c32b7ee (reused) | CODED 22:20, to verify |
| B31 | apps_sdk | c32b7ee (reused) | CODED 23:05, to verify (coder self-checking B29, B31, B45) |
| B30 | apps_sdk | 84d8e14 | CODED 22:04, to verify |
| B46 | microinteractions | 84d8e14 (reused) | CODED 22:57, to verify |
| B47 | microinteractions | 84d8e14 (reused) | CODED 23:32, to verify |
| B48 | microinteractions | 84d8e14 (reused) | CODED |
| B49 | microinteractions | 84d8e14 (reused) | CODED |
| B50 | microinteractions | 84d8e14 (reused) | CODED; coder resting |
| B32 | voice | fc1166c | CODED 21:45, to verify |
| B34 | audio | 9730319 | CODED 21:54, to verify |
| B35 | video | 0e082a6 (reused) | CODED 22:14, to verify |
| B36 | media | fc1166c (reused) | CODED 22:14, to verify |
| B41 | effects | 9730319 | CODED 22:14, to verify (claim released to B42) |
| B42 | effects | 9730319 (reused) | CODED 22:35, to verify |
| B43 | effects | 9730319 (reused) | CODED 22:48, to verify |
| B44 | effects | 9730319 (reused) | CODED 23:03, to verify (coder self-checking B34, B41–B44) |
| B51 | templates | 0e082a6 (reused) | CODED 22:52, to verify (coder self-checking B35+B51) |
| B52 | blocks | fc1166c (reused) | CODED 22:50, to verify (coder self-checking B36+B52) |

A category's next batch takes the same directory: release the previous batch's claim (the verifier wires from the
handoff; coders never edit mod.rs), then claim and start the next.

A coder that reports CODED gets the next batch (it already knows the patterns). Queue next: B37 image_studio, B39 frames, B41 effects, B45 adapters, B46 microinteractions,
B51 templates, B52 blocks; then the second batches B31, B33, B38, B40, B42–B44, B47–B50.
