# T-448: Inline input chips
> Show source ranges as atomic labels without rewriting the value.
- **priority**: medium
- **effort**: M
- **completed**: 2026-12-29

## Criteria
- [x] A field renders a named chip, navigates across it, deletes and restores its source.
  - Proof: 2026-12-29 headless 780 and 390 wide fields with a folder and label. Home, Right, Backspace left the following words intact, Meta+Z restored the label. Filtered inline_chip_offsets test passed with GUI_COLD_CHECK=1 including composition and a multibyte prefix. Clippy all targets for gui and rustfmt check passed.

## Notes
- status: done

### Next
Client integration and device checks tracked separately.
