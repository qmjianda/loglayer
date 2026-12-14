#!/usr/bin/env node
/** 预创建 coverage 目录：Vitest v8 reporter 在目录不存在时不会写出 lcov。 */
import { mkdirSync } from 'node:fs';

mkdirSync('coverage', { recursive: true });
