// Ramp-up load test — 1→50 RPS over 2 minutes, hold 1 minute, ramp down
// Usage: k6 run --out prometheus-remote-write=http://otel-collector:9090/api/v1/write tests/load/ramp-up.js

import http from 'k6/http';
import { check } from 'k6';

const TARGET_URL = __ENV.TARGET_URL || 'http://gateway:8080';

export const options = {
  scenarios: {
    ramp_up: {
      executor: 'ramping-arrival-rate',
      startRate: 1,
      timeUnit: '1s',
      preAllocatedVUs: 10,
      maxVUs: 100,
      stages: [
        { target: 50, duration: '2m' },   // ramp up
        { target: 50, duration: '1m' },   // hold
        { target: 1, duration: '1m' },    // ramp down
      ],
    },
  },
  thresholds: {
    http_req_duration: ['p(95)<3000'],
    http_req_failed: ['rate<0.15'],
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
