const accessMessages = {
  "sign-in-required": "Sign in with CMU to view this catalog data.",
  "session-unconfirmed": "Your sign-in status could not be confirmed.",
  "cmu-access-required": "Your CMU sign-in needs refreshing to access this catalog data.",
  "member-catalog-unavailable": "The CMU member catalog is unavailable.",
};

export class CatalogAccessError extends Error {
  constructor(readonly code: keyof typeof accessMessages) {
    super(accessMessages[code]);
    this.name = "CatalogAccessError";
  }
}
