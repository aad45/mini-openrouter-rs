mini-openrouter-rs

wanted to learn Rust and thought building a tiny version of OpenRouter
would be a fun way to understand how inference routing works

What works today

The gateway picks the cheapest eligible endpoint based on estimated token
usage. It can send a real chat request to Groq and return the model's reply.
The routing engine also supports first eligible, round robin, and random selection.

to try locally

Run cargo run, then open http://127.0.0.1:8080/health.

with GROQ_API_KEY set it sends a live request. Without a key, it returns
the selected provider and estimated cost.
curl http://127.0.0.1:8080/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{"model":"openai/gpt-oss-20b","messages":[{"role":"user","content":"Say hello!"}],"max_tokens":500}'

what I'm adding next
- Multiple live inference providers
- Automatic retries and provider failover
- Streaming responses (SSE)
- Latency tracking, metrics and observability
- Adaptive routing algorithms
- Failure injection and reproducible benchmarks
- Performance optimization and load testing
