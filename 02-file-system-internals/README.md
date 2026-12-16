# 第 2 章 文件系统内部结构

<a id="chap-file-system"></a>

本章详细阐述在 NetBSD 下开发文件系统背后的概念。文中给出一些代码示例，统称 `egfs`，这是一个虚构的文件系统，代表“示例文件系统”（example file system）。

本章中，“文件”一词指文件系统中可能存在的*任意*类型的对象，包括目录、普通文件、符号链接、特殊设备和命名管道。若需特指存储数据的文件，则明确使用“普通文件”（regular file）一词。

理解存储子系统这样庞大而复杂的代码并非易事。本章先给出结构概览，说明具体文件系统与虚拟文件系统（VFS）代码如何交互；接着介绍 *vnode* 接口（面向文件的接口，见 [2.2 节](2.2-vnode-interface.md)）与 *VFS* 接口（面向整个文件系统的接口，见 [2.3 节](2.3-vfs-interface.md)），然后概述现有的文件系统。这几节应按顺序阅读：它们勾勒出整个存储子系统的轮廓，为阅读和理解现有代码打下基础。

本章后续各节深入讨论具体问题与构造。这些小节可按任意顺序阅读，彼此之间有大量交叉引用以便导航。后面的小节应视为参考手册，而不是入门材料。

本章最后有一节，基于可直接复制粘贴的代码示例，概括如何从零编写一个文件系统驱动。注意该节本身不含解释，只链接到描述各要点的相应小节。

## 本章内容

- [2.1 结构概览](2.1-structural-overview.md)
- [2.2 vnode 接口概述](2.2-vnode-interface.md)
- [2.3 VFS 接口概述](2.3-vfs-interface.md)
- [2.4 文件系统概览](2.4-file-systems-overview.md)
- [2.5 初始化与清理](2.5-initialization-and-cleanup.md)
- [2.6 挂载与卸载](2.6-mounting-and-unmounting.md)
- [2.7 文件系统统计](2.7-file-system-statistics.md)
- [2.8 vnode 管理](2.8-vnode-management.md)
- [2.9 根 vnode](2.9-root-vnode.md)
- [2.10 路径名解析过程](2.10-path-name-resolution.md)
- [2.11 文件管理](2.11-file-management.md)
- [2.12 符号链接管理](2.12-symbolic-link-management.md)
- [2.13 目录管理](2.13-directory-management.md)
- [2.14 特殊节点](2.14-special-nodes.md)
- [2.15 NFS 支持](2.15-nfs-support.md)
- [2.16 逐步编写文件系统](2.16-writing-a-file-system.md)
