#!/usr/bin/env node
import * as cdk from 'aws-cdk-lib';
import { buildApp } from '../lib/app';

// All stacks are defined in lib/app.ts so the architecture tests in test/
// can build exactly the same app. Add a service in SERVICES there.
buildApp(new cdk.App());
