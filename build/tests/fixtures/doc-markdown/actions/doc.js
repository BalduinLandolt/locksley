/**
 * ```js
 * fenceAtStart();
 * ```
 */
export function fence(_) {}

/**
 * Steps:
 * - first
 *   continued
 * - second
 *
 * Later paragraph.
 */
export function list(_) {}

/**
 * A carriage return and a	tab.
 */
export function carriage(_) {}

/** Eight arguments, more than clippy's `too_many_arguments` allows. */
export function eight(_, a, b, c, d, e, f, g, h) {}

/** The JSDoc reaches the function through other comments. */
// eslint-disable-next-line no-unused-vars
/* a block comment */
export function throughComments(_) {}

export function aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(_) {}

export function aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(_) {}

export function aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(_) {}

/** @returns {boolean} */
export function bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(_) {
  return true;
}

/**
 * - [a]: https://example.com/a
 */
export function refdefInList(_) {}

/**
 * > quoted, then a fence: ``` and ~~~~ in the middle
 */
export function quoteThenFence(_) {}

/**
 * 1. first
 * 2) ```
 */
export function numbered(_) {}

/** # A heading */
export function heading(_) {}

/**
 *  * star and + plus
 */
export function star(_) {}

/** 12) twelve is a marker too, 3.5 in the middle is not */
export function twelve(_) {}

export function aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(_) {
  return 1;
}

/** @returns {boolean} */
export function bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(_) {
  return true;
}
