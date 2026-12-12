/** Request header set by `proxy.ts` (only, the client value is always dropped) when the request arrived on the
 * personal domain of a Space: its value is the domain. Server components read it to build links without the slug. */
export const SPACE_DOMAIN_HEADER = "x-noct-space-domain";
