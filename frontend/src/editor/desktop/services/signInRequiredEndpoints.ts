/** Offline-first desktop build: never gate local backend tools behind cloud sign-in. */
export function requiresSignIn(_endpointName: string): boolean {
  return false;
}
