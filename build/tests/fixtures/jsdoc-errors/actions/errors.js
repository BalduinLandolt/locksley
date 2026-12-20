/**
 * @param {Number} x
 * @param {number|string} y
 * @param {Element} el
 * @param {number} missing
 * @param {number} [z]
 * @returns {object}
 */
export function unknownTypes(_, x, y, z) {
  return x;
}

/** @returns {number} */
export function noValue(_) {}

/** @returns {void} */
export function voidWithValue(_) {
  return 1;
}

/** @returns a value */
export function untypedReturns(_) {
  return 1;
}

/**
 * @param {number} x
 * @param {string} x
 */
export function twice(_, x) {}

/**
 * @param x {number} the type after the name
 */
export function typeAfterName(_, x) {}
