import { Annotations, CfnOutput, RemovalPolicy } from 'aws-cdk-lib';
import { ICertificate } from 'aws-cdk-lib/aws-certificatemanager';
import { Distribution, OriginAccessIdentity, SecurityPolicyProtocol } from 'aws-cdk-lib/aws-cloudfront';
import { S3BucketOrigin } from 'aws-cdk-lib/aws-cloudfront-origins';
import { Effect, PolicyStatement } from 'aws-cdk-lib/aws-iam';
import { LogGroup, RetentionDays } from 'aws-cdk-lib/aws-logs';
import { AaaaRecord, ARecord, HostedZone, RecordTarget } from 'aws-cdk-lib/aws-route53';
import { CloudFrontTarget } from 'aws-cdk-lib/aws-route53-targets';
import { Bucket } from 'aws-cdk-lib/aws-s3';
import { BucketDeployment, Source } from 'aws-cdk-lib/aws-s3-deployment';
import { Construct } from 'constructs';

export type StaticWebsiteStackProps = {
    domainName: string,
    destinationPath: string,
    originAccessIdentityId: string,
    certificate: ICertificate,
    sourcePath: string,
}

export class SinglePageApplication extends Construct {
    constructor(scope: Construct, id: string, {
        domainName,
        destinationPath: artifactPath,
        originAccessIdentityId,
        certificate,
        sourcePath,
    }: StaticWebsiteStackProps) {
        super(scope, id);

        const zone = HostedZone.fromLookup(this, "HostedZone", {
            domainName: "arithmico.com"
        });

        const bucket = Bucket.fromBucketName(this, "Bucket", "arithmico-application-artifacts");

        const originAccessIdentity = OriginAccessIdentity.fromOriginAccessIdentityId(
            this,
            "OriginAccessIdentityId",
            originAccessIdentityId
        );

        const distribution = new Distribution(this, "Distribution", {
            certificate,
            domainNames: [domainName],
            enableIpv6: true,
            minimumProtocolVersion: SecurityPolicyProtocol.TLS_V1_3_2025,
            defaultBehavior: {
                origin: S3BucketOrigin.withOriginAccessIdentity(bucket, {
                    originAccessIdentity,
                    originPath: artifactPath,
                }),
            },
            defaultRootObject: "/index.html",
            errorResponses: [
                {
                    httpStatus: 404,
                    responseHttpStatus: 200,
                    responsePagePath: "/index.html"
                },
                {
                    httpStatus: 403,
                    responseHttpStatus: 200,
                    responsePagePath: "/index.html"
                }
            ]
        });

        Annotations.of(distribution).acknowledgeWarning(
            "@aws-cdk/aws-cloudfront-origins:updateImportedBucketPolicyOai"
        );

        new CfnOutput(this, `${id}-distribution-url`, {
            value: `https://${distribution.distributionDomainName}`,
        });

        const logGroup = new LogGroup(this, "BucketDeploymentLogGroup", {
            removalPolicy: RemovalPolicy.DESTROY,
            retention: RetentionDays.THREE_MONTHS,
        });

        const deployment = new BucketDeployment(this, "BucketDeployment", {
            sources: [Source.asset(sourcePath)],
            destinationKeyPrefix: artifactPath,
            destinationBucket: bucket,
            distribution,
            distributionPaths: ["/*"],
            retainOnDelete: true,
            logGroup,
        });

        deployment.handlerRole.addToPrincipalPolicy(new PolicyStatement({
            resources: [logGroup.logGroupArn],
            actions: ["logs:CreateLogGroup"],
            effect: Effect.DENY,
        }));

        new CfnOutput(this, 'DistributionId', {
            value: distribution.distributionId,
            key: "DistributionId"
        });

        const target = RecordTarget.fromAlias(
            new CloudFrontTarget(distribution)
        );

        new ARecord(this, "ARecord", {
            zone,
            recordName: domainName,
            target
        });

        new AaaaRecord(this, "AaaaRecord", {
            zone,
            recordName: domainName,
            target
        });
    }
}
