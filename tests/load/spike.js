// Spike load test — baseline 5 RPS, spike to 100 RPS for 30s, return to baseline
// Usage: k6 run --out prometheus-remote-write=http://otel-collector:9090/api/v1/write tests/load/spike.js

import http from 'k6/http';
import { check } from 'k6';

const TARGET_URL = __ENV.TARGET_URL || 'http://gateway:8080';

export const options = {
  scenarios: {
    spike: {
      executor: 'ramping-arrival-rate',
      startRate: 5,
      timeUnit: '1s',
      preAllocatedVUs: 10,
      maxVUs: 200,
      stages: [
        { target: 5, duration: '1m' },     // baseline
        { target: 100, duration: '10s' },  // spike up
        { target: 100, duration: '30s' },  // hold spike
        { target: 5, duration: '10s' },    // spike down
        { target: 5, duration: '1m' },     // return to baseline
      ],
    },
  },
  thresholds: {
    http_req_duration: ['p(95)<5000'],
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
