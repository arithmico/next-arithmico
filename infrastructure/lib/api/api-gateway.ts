import { CfnDomainName, CfnRestApi, Cors, DomainName, EndpointAccessMode, EndpointType, LambdaRestApi, RestApi, SecurityPolicy } from "aws-cdk-lib/aws-apigateway";
import { Certificate, CertificateValidation, ICertificate } from "aws-cdk-lib/aws-certificatemanager";
import { IFunction } from "aws-cdk-lib/aws-lambda";
import { AaaaRecord, ARecord, IHostedZone, RecordTarget } from "aws-cdk-lib/aws-route53";
import { ApiGatewayDomain } from "aws-cdk-lib/aws-route53-targets";
import { Construct } from "constructs";

export interface ApiGatewayProps {
    environment: string;
    lambda: IFunction;
    domainName: string;
    zone: IHostedZone;
}

export class ApiGateway extends Construct {
    public readonly api: RestApi;
    public readonly certificate: ICertificate;
    public readonly ipv4Record: ARecord;
    public readonly ipv6Record: AaaaRecord;

    constructor(scope: Construct, id: string, props: ApiGatewayProps) {
        super(scope, id);

        this.certificate = new Certificate(this, "Certificate", {
            domainName: props.domainName,
            validation: CertificateValidation.fromDns(props.zone),
        });

        this.api = new LambdaRestApi(this, "Api", {
            handler: props.lambda,
            endpointTypes: [EndpointType.REGIONAL],
            defaultCorsPreflightOptions: {
                allowOrigins: Cors.ALL_ORIGINS,
                allowHeaders: [
                    "Content-Type",
                    "Authorization",
                    "X-Hub-Signature-256"
                ]
            },
            disableExecuteApiEndpoint: true,
            domainName: {
                domainName: props.domainName,
                certificate: this.certificate,
                securityPolicy: SecurityPolicy.TLS13_1_2_PFS_PQ_2025_09,
                endpointAccessMode: EndpointAccessMode.STRICT,
            },
        });

        const restApi = this.api.node.defaultChild as CfnRestApi;
        const domain = this.api.domainName!.node.defaultChild as CfnDomainName;
        restApi.addPropertyOverride("EndpointConfiguration.IpAddressType", "dualstack");
        domain.addPropertyOverride("EndpointConfiguration.IpAddressType", "dualstack");

        const target = RecordTarget.fromAlias(new ApiGatewayDomain(
            this.api.domainName!
        ));

        this.ipv4Record = new ARecord(this, "Ipv4Record", {
            zone: props.zone,
            recordName: props.domainName,
            target
        });

        this.ipv6Record = new AaaaRecord(this, "Ipv6Record", {
            zone: props.zone,
            recordName: props.domainName,
            target
        });
    }
}
