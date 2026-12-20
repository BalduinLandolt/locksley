/**
 * @param {number} n
 * @param {string} s
 * @param {boolean} b
 * @param {*} star
 * @param {any} anything
 * @param untyped
 * @returns {boolean}
 */
export function allKinds(_, n, s, b, star, anything, untyped, notDocumented) {
  return true;
}

/** @returns {number} */
export function aNumber(_) {
  return 1;
}

/** @return {string} */
export function aString(_) {
  return "";
}

/** @returns {*} */
export function anything(_) {
  return null;
}

/** @returns {void} */
export function nothing(_) {}
