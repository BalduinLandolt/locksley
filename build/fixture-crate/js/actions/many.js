/**
 * ```
 * compile_error!("an unclosed JSDoc fence must not become a Rust doctest");
 * - a list item
 *   with a continuation, which clippy's doc_lazy_continuation flags
 *
 * @param {number} a
 * @param {number} b
 * @param {number} c
 * @param {number} d
 * @param {string} e
 * @param {string} f
 * @param {boolean} g
 * @param h
 */
export function eightArguments(_, a, b, c, d, e, f, g, h) {}
