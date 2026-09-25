// Constant rate load test — 10 RPS for 60 seconds
// Usage: k6 run --out prometheus-remote-write=http://otel-collector:9090/api/v1/write tests/load/constant-rate.js

import http from 'k6/http';
import { check, sleep } from 'k6';

const TARGET_URL = __ENV.TARGET_URL || 'http://gateway:8080';
const RPS = parseInt(__ENV.LOAD_RPS || '10', 10);

export const options = {
  scenarios: {
    constant_rate: {
      executor: 'constant-arrival-rate',
      rate: RPS,
      duration: '60s',
      preAllocatedVUs: 10,
      maxVUs: 50,
    },
  },
  thresholds: {
    http_req_duration: ['p(95)<2000'],
    http_req_failed: ['rate<0.1'],
  },
};

const PAYLOAD = JSON.stringify({
  model: 'gpt-4o',
  messages: [{ role: 'user', content: 'Hello' }],
  stream: false,
});

const PARAMS = {
  headers: { 'Content-Type': 'application/json' },
};

export default function () {
  const res = http.post(`${TARGET_URL}/v1/chat/completions`, PAYLOAD, PARAMS);
  check(res, {
    'status is 200': (r) => r.status === 200,
    'has choices': (r) => {
      try {
        return JSON.parse(r.body).choices.length > 0;
      } catch {
        return false;
      }
    },
  });
}
