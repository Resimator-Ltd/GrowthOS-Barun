# Answers from the documentation of a provider

They stand in for recorded real answers until step 2.0 has tried each provider (F24). Read on 30 December 2026.

| File | From | Changed |
| --- | --- | --- |
| `mistral-json.json` | https://docs.mistral.ai/inference/conversations/structured-output/json-mode | No |
| `mistral-thinking.json` | https://docs.mistral.ai/inference/conversations/reasoning | What the model thought is shortened. The example ends before its answer, so that part is ours, in the shape that the page describes |
| `openai-chat.json` | https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create | No |
| `gemini-interaction.json` | https://ai.google.dev/api/interactions-api | No |
| `deepseek-chat.json` | https://api-docs.deepseek.com/api/create-chat-completion | No |
| `claude-message.json` | https://platform.claude.com/docs/en/api/messages/create | No |

The errors in `provider.rs` are from https://docs.mistral.ai/resources/error-glossary,
https://platform.claude.com/docs/en/api/errors, https://api-docs.deepseek.com/quick_start/error_codes, https://ai.google.dev/gemini-api/docs/api-errors and
https://developers.openai.com/api/docs/guides/error-codes.
