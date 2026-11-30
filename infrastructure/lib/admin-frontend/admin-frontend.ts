import { Fn, Stack, StackProps } from "aws-cdk-lib";
import { Construct } from "constructs";
import { SinglePageApplication } from "../single-page-application";
import { Certificate } from "aws-cdk-lib/aws-certificatemanager";
import { getAdminFrontendHostname } from "./admin-frontend-hostname";

export type AdminFrontendStackProps = StackProps & {
    artifact: string,
    environment: string,
};

export class AdminFrontendStack extends Stack {
    constructor(scope: Construct, id: string, { artifact, environment, ...props }: AdminFrontendStackProps) {
        super(scope, id, props);

        const domainName = getAdminFrontendHostname(environment);

        const originAccessIdentityId = Fn.getStackOutput(
            "artifacts",
            "OriginAccessIdentityId"
        );

        const certificateArn = Fn.getStackOutput(
            `admin-frontend-certificate-${environment}`,
            "CertificateArn",
            "us-east-1",
        );

        const certificate = Certificate.fromCertificateArn(this, "Certificate", certificateArn);

        new SinglePageApplication(this, "Application", {
            destinationPath: `admin-frontend/${artifact}/main/web`,
            sourcePath: "../packages/applications/admin-frontend/dist",
            domainName,
            originAccessIdentityId,
            certificate,
        });
    }
}
