export function noContext() {}

export function rest(_, ...values) {}

export function defaultValue(_, x = 1) {}

export function destructured(_, { a, b }) {}

export function badContext({ el, target }) {}

export function renamedContext({ el: element }) {}

export function arrayContext([el]) {}

export function contextDefault(ctx = {}) {}

export async function later(_) {}

export function* steps(_) {}

export function dollarParam(_, $x) {}

export function selfParam(_, self) {}
