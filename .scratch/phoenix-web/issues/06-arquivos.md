# 06: Consultar arquivos e Git

Status: ready-for-agent

Fonte: [Phoenix Web](../spec.md), histórias 39–45, 50–51.

Bloqueado por: 03.

## Critérios de aceite

- [ ] Ler árvore e prévias protegidas sob demanda e indicar rascunhos.
- [ ] Comparar alterações da worktree e commits sem alterar o índice; tratar limites e dados obsoletos.

## Evidências de implementação

[Registro de execução](../execution.md#etapa-06)

## Comments

Implementado localmente em be7fb21b9f, com integração em c5f8020f32 e revisões 922ad85bef e b022713713. Aceite integrado em aberto. Falta a matriz integrada de duas worktrees, links, junções, limites de imagem e diff.
