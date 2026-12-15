# 02: Parear e acessar pela rede privada

Status: ready-for-agent

Fonte: [Phoenix Web](../spec.md), histórias 5–8, 10–16, 48.

Bloqueado por: 01.

## Critérios de aceite

- [ ] Aprovar, recusar ou revogar cada cliente; proteger dados e ações inclusive no acesso local.
- [ ] Supervisionar o Serve privado e mostrar URL e QR sem modificar outros serviços. Explicar erros preservando o acesso local.

## Evidências de implementação

[Registro de execução](../execution.md#etapa-02)

## Comments

Implementado localmente em 9cc7ab042b, com integração em c5f8020f32 e revisões 922ad85bef e b022713713. Aceite integrado em aberto. A rede de teste precisa permitir Serve e HTTPS para validar endereço privado, QR Code e convivência entre publicações.
