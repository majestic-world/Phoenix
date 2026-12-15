# 01: Ativar o servidor local e instalar a interface incorporada

Status: ready-for-agent

Fonte: [Phoenix Web](../spec.md), histórias 1–4, 9–11, 46, 48, 52.

Bloqueado por: Nenhum.

## Critérios de aceite

- [ ] Iniciar pela preferência ou por opção persistida, reservar a primeira porta disponível e abrir a PWA local sem recursos externos.
- [ ] Parar libera a porta; endereço reflete conflitos e interface instalada renova os recursos.

## Evidências de implementação

[Registro de execução](../execution.md#etapa-01)

## Comments

Implementado localmente em 7f14f9dc0c, com integração em c5f8020f32 e revisões 922ad85bef e b022713713. Aceite integrado em aberto. A porta 3000 está reservada pelo Windows nesta máquina. Ainda falta exercitar 3000 livre e esgotamento.
