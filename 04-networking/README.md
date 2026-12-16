# 第 4 章 网络

<a id="chap-networking-core"></a>

本章描述与核心网络相关的代码模块。首先讨论核心网络组件：路由代码、套接字与 mbuf。随后关注 TCP/IP 协议族。关于网络协议栈提供的服务（包括各种伪设备）的信息，见[网络服务](../05-networking-services/README.md)一章。

本章只描述涉及的接口，旨在为希望使用这些代码的读者提供概览。对网络子系统大部分内容的逐行讨论见 *TCP/IP Illustrated, Vol. 2*。该书今天大体仍然准确，本章不试图重写已经写过的内容。

## 本章内容

- [4.1 路由](4.1-routing.md)
- [4.2 套接字](4.2-sockets.md)
- [4.3 mbuf](4.3-mbufs.md)
- [4.4 IP 层](4.4-ip-layer.md)
- [4.5 UDP](4.5-udp.md)
- [4.6 TCP](4.6-tcp.md)
