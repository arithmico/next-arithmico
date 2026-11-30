#!/usr/bin/env node
import { getStringParameterOrThrow } from '../lib/utils';
import { App } from 'aws-cdk-lib';
import { AdminFrontendCertificateStack } from '../lib/admin-frontend/admin-frontend-certificate';
import { AdminFrontendStack } from '../lib/admin-frontend/admin-frontend';

const account = getStringParameterOrThrow("AWS_ACCOUNT_ID");
const region = getStringParameterOrThrow("AWS_REGION");

const environment = getStringParameterOrThrow("CDK_DEPLOY_ENVIRONMENT");
const artifact = getStringParameterOrThrow("CDK_DEPLOY_ARTIFACT");

const app = new App();

const env = {
    account,
    region
};

const certificateStack = new AdminFrontendCertificateStack(app, `admin-frontend-certificate-${environment}`, {
    env: {
        account: env.account,
        region: "us-east-1"
    },
    environment,
    terminationProtection: environment === "production",
});

const adminFrontend = new AdminFrontendStack(app, `admin-frontend-${environment}`, {
    env,
    artifact,
    environment,
    terminationProtection: environment === "production",
});
adminFrontend.addStackDependency(certificateStack);
