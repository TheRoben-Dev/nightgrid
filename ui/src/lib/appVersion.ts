declare const __APP_VERSION__: string | undefined;

/**
 * The version this interface was built with (package.json), shown until the
 * backend answers, so the sidebar never flashes an old hard-coded number.
 */
export const APP_VERSION: string = typeof __APP_VERSION__ === "string" ? __APP_VERSION__ : "";
