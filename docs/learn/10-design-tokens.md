# 10. Design tokens

A token is a named value, like `SP_8`, used instead of a bare number. Change it once and every view follows. Rust ideas used: `const`, `struct` with fields, plain functions you can test.

## Constants

`src/ui/tokens.rs` holds the numbers. Spacing steps (`src/ui/tokens.rs:6` to `src/ui/tokens.rs:10`), text sizes (`src/ui/tokens.rs:12` to `src/ui/tokens.rs:14`) and radii (`src/ui/tokens.rs:16`, `src/ui/tokens.rs:17`) are `const` values of type `Pixels`. A test checks the spacing steps are multiples of 4 (`src/ui/tokens.rs:241`).

Views use them, for example the status bar height `tokens::STATUS_HEIGHT` (`src/ui/tab.rs:892`, `src/ui/tokens.rs:20`).

## Colour roles

Colours depend on light or dark, the accent colour and the backdrop, so they are a struct, `Palette` (`src/ui/tokens.rs:107`). `Palette::new` fills each role (`src/ui/tokens.rs:124`); `apply` in `src/ui/theme.rs:36` builds one and copies roles into the GPUI theme, for example the ring (`src/ui/theme.rs:60`).

## Contrast

WCAG contrast is a ratio of two brightness values. `luminance` (`src/ui/tokens.rs:168`) turns a colour into brightness, and `contrast` (`src/ui/tokens.rs:189`) lays the colour over its layer, and the layer over a grey backdrop, then divides. `worst_contrast` (`src/ui/tokens.rs:158`) tries a dark and a light backdrop and keeps the lowest number.

Rules in the tests: icons and focus ring at least 3, text at least 4.5 (`src/ui/tokens.rs:203`, `src/ui/tokens.rs:219`).

## Focus

The focus ring is the accent colour, unless the accent is too faint. Then `Palette::new` swaps in the text colour (`src/ui/tokens.rs:150`). The address bar and filter box draw it as a 2px border when focused (`src/ui/tab.rs:864`). The file list draws its ring only when focus came from the keyboard (`src/ui/tab.rs:911`, `src/ui/tab.rs:1131`).
