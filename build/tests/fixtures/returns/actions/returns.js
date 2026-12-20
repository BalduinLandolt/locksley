/** No `@returns`, a value: `Any`. */
export function value({ el }) {
  if (el) {
    return el.id;
  }
}

/** No `@returns`, only `return;` and returns of nested functions: `Stmts`. */
export function statements({ el }) {
  if (!el) return;
  el.addEventListener("click", () => {
    return 1;
  });
  [1].map(function (x) {
    return x;
  });
  class Inner {
    m() {
      return 2;
    }
  }
}

/** A value from deep inside: `Any`. */
export function nested(_) {
  for (const x of [1]) {
    try {
      switch (x) {
        case 1:
          return x;
      }
    } finally {
    }
  }
}
