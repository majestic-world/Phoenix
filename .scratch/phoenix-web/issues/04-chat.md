# 04: Conversar com agentes e criar abas

Status: ready-for-agent

Fonte: [Phoenix Web](../spec.md), histórias 24–31, 34–38.

Bloqueado por: 03.

## Critérios de aceite

- [ ] Criar abas no contexto escolhido; entregar prompts uma vez sem perder rascunhos ou foco.
- [ ] Acompanhar conversas, perguntas, tarefas e código; interromper e agendar o próximo turno com cancelamento.

## Evidências de implementação

[Registro de execução](../execution.md#etapa-04)

## Comments

Implementado localmente em 5daa840626, com integração em c5f8020f32 e revisões 922ad85bef e b022713713. Aceite integrado em aberto. O teste integrado usa um agente ACP local; falta repetir nos demais adaptadores e na disputa por uma pergunta entre interfaces.
