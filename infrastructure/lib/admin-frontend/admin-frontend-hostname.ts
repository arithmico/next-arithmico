export function getAdminFrontendHostname(environment: string): string {
    return environment === "production"
        ? "admin.arithmico.com"
        : `${environment}.admin.arithmico.com`;
}
